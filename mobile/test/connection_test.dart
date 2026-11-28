import 'dart:async';

import 'package:fake_async/fake_async.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:rust_sonar_remote/core/backoff.dart';
import 'package:rust_sonar_remote/core/connection.dart';
import 'package:rust_sonar_remote/core/models.dart';
import 'package:rust_sonar_remote/core/pairing.dart';

/// WebSocket de mentira controlado por el test.
class FakeLink implements WsLink {
  final controller = StreamController<dynamic>();
  final sent = <String>[];
  bool closed = false;

  @override
  Stream<dynamic> get stream => controller.stream;
  @override
  void send(String text) => sent.add(text);
  @override
  Future<void> close() async {
    if (closed) return;
    closed = true;
    await controller.close();
  }

  void serverSends(String msg) => controller.add(msg);
  void drop() => close();
}

const link = PcLink(host: '192.168.1.9', port: 7879, token: 'tok-0123456789abcdef', name: 'PC');
const meters = '{"type":"meters","game":0.5,"chat":0,"media":0,"aux":0,"master":0,"mic_in":0,"mic_out":0,"stream":0}';

void main() {
  test('backoff exponencial con tope', () {
    final b = Backoff(jitter: 0);
    expect([for (var i = 0; i < 7; i++) b.next().inMilliseconds], [500, 1000, 2000, 4000, 8000, 15000, 15000]);
    b.reset();
    expect(b.next().inMilliseconds, 500);
    final j = Backoff(jitter: 0.2);
    for (var i = 0; i < 50; i++) {
      j.reset();
      expect(j.next().inMilliseconds, inInclusiveRange(400, 600));
    }
  });

  test('reconecta con backoff tras fallos y cortes, y reenvía la suscripción del micro', () {
    fakeAsync((async) {
      final attempts = <Duration>[];
      final links = <FakeLink>[];
      var failures = 2;
      final statuses = <ConnStatus>[];
      final metersSeen = <Meters>[];
      RemoteState? lastState;
      final start = async.elapsed;

      final conn = RemoteConnection(
        link: link,
        backoff: Backoff(jitter: 0),
        connector: (uri, headers) async {
          attempts.add(async.elapsed - start);
          expect(uri.toString(), 'ws://192.168.1.9:7879/api/remote/ws');
          expect(headers['Authorization'], 'Bearer tok-0123456789abcdef');
          if (failures-- > 0) throw Exception('sin red');
          final l = FakeLink();
          links.add(l);
          return l;
        },
        onState: (s) => lastState = s,
        onMeters: metersSeen.add,
        onStatus: (s, _) => statuses.add(s),
      );

      conn.setMicMeters(true);
      conn.start();
      async.flushMicrotasks();
      // Falla a los 0 ms, reintenta a los 500 ms, falla, reintenta a los 1500 ms (500 + 1000) y conecta.
      async.elapse(const Duration(milliseconds: 1600));
      expect(attempts, [Duration.zero, const Duration(milliseconds: 500), const Duration(milliseconds: 1500)]);
      expect(conn.status, ConnStatus.connected);
      expect(links.single.sent, contains('{"type":"subscribe","mic_meters":true}'));

      links.single.serverSends('{"type":"state","state":{"name":"PC"}}');
      links.single.serverSends(meters);
      async.flushMicrotasks();
      expect(lastState?.name, 'PC');
      expect(metersSeen.last.game, 0.5);

      // Se corta: vuelve a intentar enseguida (el backoff se reinició al conectar).
      links.single.drop();
      async.flushMicrotasks();
      expect(conn.status, ConnStatus.reconnecting);
      expect(metersSeen.last.game, 0, reason: 'vúmetros a cero mientras no hay conexión');
      async.elapse(const Duration(milliseconds: 500));
      expect(links.length, 2);
      expect(conn.status, ConnStatus.connected);
      expect(links.last.sent, contains('{"type":"subscribe","mic_meters":true}'), reason: 'se reenvía al reconectar');

      expect(statuses.first, ConnStatus.connecting);
      expect(statuses, containsAllInOrder([ConnStatus.connecting, ConnStatus.reconnecting, ConnStatus.connected, ConnStatus.reconnecting, ConnStatus.connected]));
      unawaited(conn.stop());
      async.flushMicrotasks();
      expect(conn.status, ConnStatus.stopped);
    });
  });

  test('conexión muerta (WiFi cortada sin aviso): sin mensajes en 4 s se cierra y reconecta', () {
    fakeAsync((async) {
      final links = <FakeLink>[];
      final conn = RemoteConnection(
        link: link,
        backoff: Backoff(jitter: 0),
        connector: (_, _) async {
          final l = FakeLink();
          links.add(l);
          return l;
        },
        onState: (_) {},
        onMeters: (_) {},
        onStatus: (_, _) {},
      );
      conn.start();
      async.flushMicrotasks();
      expect(links.length, 1);
      // Mientras llegan vúmetros no pasa nada.
      for (var i = 0; i < 100; i++) {
        links.first.serverSends(meters);
        async.elapse(const Duration(milliseconds: 50));
      }
      expect(links.first.closed, isFalse);
      // Silencio: a los 4 s el watchdog cierra; a los 500 ms reintenta.
      async.elapse(const Duration(seconds: 4));
      expect(links.first.closed, isTrue);
      async.elapse(const Duration(milliseconds: 600));
      expect(links.length, 2);
      // Además manda un ping de aplicación cada 5 s.
      async.elapse(const Duration(seconds: 3));
      links.last.serverSends(meters);
      async.elapse(const Duration(seconds: 2));
      expect(links.last.sent, contains('{"type":"ping"}'));
      unawaited(conn.stop());
      async.flushMicrotasks();
    });
  });

  test('token revocado: deja de reintentar y avisa', () {
    fakeAsync((async) {
      var tries = 0;
      final conn = RemoteConnection(
        link: link,
        backoff: Backoff(jitter: 0),
        connector: (_, _) async {
          tries++;
          throw Exception('401');
        },
        isUnauthorized: () async => true,
        onState: (_) {},
        onMeters: (_) {},
        onStatus: (_, _) {},
      );
      conn.start();
      async.elapse(const Duration(seconds: 30));
      expect(tries, 1);
      expect(conn.status, ConnStatus.unauthorized);
      expect(conn.isRunning, isFalse);
    });
  });

  test('stop mientras espera para reintentar: no vuelve a conectar', () {
    fakeAsync((async) {
      var tries = 0;
      final conn = RemoteConnection(
        link: link,
        backoff: Backoff(jitter: 0),
        connector: (_, _) async {
          tries++;
          throw Exception('sin red');
        },
        onState: (_) {},
        onMeters: (_) {},
        onStatus: (_, _) {},
      );
      conn.start();
      async.elapse(const Duration(milliseconds: 100));
      unawaited(conn.stop());
      async.elapse(const Duration(seconds: 60));
      expect(tries, 1);
      expect(conn.status, ConnStatus.stopped);
    });
  });

  test('cuándo se busca la PC en otra IP: al 2.º fallo y después cada 6', () {
    expect([for (var f = 1; f <= 20; f++) if (shouldRelocate(f)) f], [2, 8, 14, 20]);
  });

  test('IP cambiada: tras 2 fallos busca la PC; si no la encuentra sigue con backoff', () {
    fakeAsync((async) {
      final calls = <Duration>[];
      final statuses = <ConnStatus>[];
      var tries = 0;
      final conn = RemoteConnection(
        link: link,
        backoff: Backoff(jitter: 0),
        connector: (_, _) async {
          tries++;
          throw Exception('no responde');
        },
        relocate: () async {
          calls.add(async.elapsed);
          await Future<void>.delayed(const Duration(seconds: 6)); // lo que tarda el mDNS
          return false;
        },
        onState: (_) {},
        onMeters: (_) {},
        onStatus: (s, _) => statuses.add(s),
      );
      conn.start();
      // Fallo 1 (0 ms) → espera 500 ms → fallo 2 → busca 6 s → espera 1 s → fallo 3 …
      async.elapse(const Duration(seconds: 10));
      expect(calls, [const Duration(milliseconds: 500)], reason: 'una sola búsqueda, no en cada reintento');
      expect(statuses, contains(ConnStatus.searching));
      expect(tries, greaterThanOrEqualTo(3));
      unawaited(conn.stop());
      async.flushMicrotasks();
    });
  });

  test('IP cambiada y encontrada: reintenta enseguida (el dueño reabre con la IP nueva)', () {
    fakeAsync((async) {
      var tries = 0;
      final attempts = <Duration>[];
      final conn = RemoteConnection(
        link: link,
        backoff: Backoff(jitter: 0),
        connector: (_, _) async {
          tries++;
          attempts.add(async.elapsed);
          throw Exception('no responde');
        },
        relocate: () async => true,
        onState: (_) {},
        onMeters: (_) {},
        onStatus: (_, _) {},
      );
      conn.start();
      async.elapse(const Duration(milliseconds: 600));
      // 0 ms, 500 ms (2.º fallo → la encuentra) y enseguida otro intento sin esperar el backoff.
      expect(attempts.take(3), [Duration.zero, const Duration(milliseconds: 500), const Duration(milliseconds: 500)]);
      unawaited(conn.stop());
      async.flushMicrotasks();
      expect(tries, 3);
    });
  });
}
