import 'dart:async';

import 'package:web_socket_channel/io.dart';

import 'backoff.dart';
import 'models.dart';
import 'pairing.dart';

/// Un WebSocket abierto (interfaz mínima para poder probar la reconexión sin red).
abstract class WsLink {
  Stream<dynamic> get stream;
  void send(String text);
  Future<void> close();
}

typedef WsConnector = Future<WsLink> Function(Uri uri, Map<String, String> headers);

/// Conector real: `web_socket_channel` sobre dart:io (manda la cabecera Authorization).
Future<WsLink> ioConnector(Uri uri, Map<String, String> headers) async {
  final channel = IOWebSocketChannel.connect(
    uri,
    headers: headers,
    connectTimeout: const Duration(seconds: 5),
    pingInterval: const Duration(seconds: 10),
  );
  await channel.ready;
  return _IoLink(channel);
}

class _IoLink implements WsLink {
  _IoLink(this._c);
  final IOWebSocketChannel _c;
  @override
  Stream<dynamic> get stream => _c.stream;
  @override
  void send(String text) => _c.sink.add(text);
  @override
  Future<void> close() async => _c.sink.close();
}

enum ConnStatus { connecting, connected, reconnecting, unauthorized, stopped }

/// Mantiene el WebSocket con la PC: reconecta solo con backoff exponencial, detecta conexiones
/// muertas (sin mensajes en [staleAfter]: los vúmetros llegan a 20 Hz) y reenvía la suscripción
/// a los vúmetros del micro al reconectar.
class RemoteConnection {
  RemoteConnection({
    required this.link,
    required this.onState,
    required this.onMeters,
    required this.onStatus,
    this.isUnauthorized,
    WsConnector? connector,
    Backoff? backoff,
    this.staleAfter = const Duration(seconds: 4),
    this.pingEvery = const Duration(seconds: 5),
  })  : _connector = connector ?? ioConnector,
        _backoff = backoff ?? Backoff();

  final PcLink link;
  final void Function(RemoteState state) onState;
  final void Function(Meters meters) onMeters;
  final void Function(ConnStatus status, int attempt) onStatus;

  /// Tras un fallo: ¿fue por el token? (p. ej. un GET que da 401). Si sí, deja de reintentar.
  final Future<bool> Function()? isUnauthorized;
  final Duration staleAfter;
  final Duration pingEvery;

  final WsConnector _connector;
  final Backoff _backoff;

  bool _running = false;

  /// Cambia en cada start/stop: un bucle de una conexión anterior que todavía no terminó se da
  /// cuenta y no reconecta (si no, un stop+start rápido abriría dos WebSockets).
  int _generation = 0;
  bool _micMeters = false;
  WsLink? _ws;
  Timer? _watchdog;
  Timer? _ping;
  Completer<void>? _wait;
  ConnStatus _status = ConnStatus.stopped;

  ConnStatus get status => _status;
  bool get isRunning => _running;

  void start() {
    if (_running) return;
    _running = true;
    unawaited(_loop(++_generation));
  }

  Future<void> stop() async {
    _running = false;
    _generation++;
    _wakeUp();
    _stopTimers();
    final ws = _ws;
    _ws = null;
    await ws?.close();
    _setStatus(ConnStatus.stopped);
  }

  /// Pide (o deja de pedir) los vúmetros del micro. Se recuerda y se reenvía al reconectar.
  void setMicMeters(bool on) {
    if (_micMeters == on) return;
    _micMeters = on;
    _ws?.send(subscribeMessage(micMeters: on));
  }

  void _setStatus(ConnStatus s) {
    _status = s;
    onStatus(s, _backoff.attempt);
  }

  Future<void> _loop(int generation) async {
    bool alive() => _running && generation == _generation;
    var first = true;
    while (alive()) {
      _setStatus(first ? ConnStatus.connecting : ConnStatus.reconnecting);
      first = false;
      try {
        final ws = await _connector(link.ws, link.authHeaders);
        if (!alive()) {
          await ws.close();
          break;
        }
        _ws = ws;
        _backoff.reset();
        _setStatus(ConnStatus.connected);
        if (_micMeters) ws.send(subscribeMessage(micMeters: true));
        _ping = Timer.periodic(pingEvery, (_) => _ws?.send(pingMessage));
        _armWatchdog();
        await for (final data in ws.stream) {
          _armWatchdog();
          switch (ServerMessage.parse(data)) {
            case StateMessage(:final state):
              onState(state);
            case MetersMessage(:final meters):
              onMeters(meters);
            case PongMessage() || null:
              break;
          }
        }
      } catch (_) {
        // Falló la conexión o se cortó: se reintenta abajo.
      }
      if (!alive()) break;
      _stopTimers();
      _ws = null;
      if (isUnauthorized != null && await isUnauthorized!()) {
        if (!alive()) break;
        _running = false;
        _setStatus(ConnStatus.unauthorized);
        return;
      }
      onMeters(Meters.zero); // que los vúmetros no se queden congelados
      _setStatus(ConnStatus.reconnecting);
      await _sleep(_backoff.next());
    }
  }

  /// Sin mensajes en [staleAfter]: la conexión está muerta (WiFi cortada sin aviso). Se cierra
  /// para que el bucle reconecte.
  void _armWatchdog() {
    _watchdog?.cancel();
    _watchdog = Timer(staleAfter, () => _ws?.close());
  }

  void _stopTimers() {
    _watchdog?.cancel();
    _watchdog = null;
    _ping?.cancel();
    _ping = null;
  }

  Future<void> _sleep(Duration d) {
    final c = _wait = Completer<void>();
    final t = Timer(d, () {
      if (!c.isCompleted) c.complete();
    });
    return c.future.whenComplete(t.cancel);
  }

  void _wakeUp() {
    final c = _wait;
    if (c != null && !c.isCompleted) c.complete();
  }
}
