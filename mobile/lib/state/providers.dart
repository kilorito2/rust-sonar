import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:wakelock_plus/wakelock_plus.dart';

import '../core/api_client.dart';
import '../core/connection.dart';
import '../core/discovery.dart';
import '../core/models.dart';
import '../core/pairing.dart';
import '../core/storage.dart';

/// Se sobreescribe en main() con las preferencias ya cargadas.
final prefsProvider = Provider<Prefs>((ref) => throw UnimplementedError('prefsProvider sin inicializar'));

final pcStoreProvider = Provider<PcStore>((ref) => PcStore());

// ───────────────────────── Ajustes de la app ─────────────────────────

class AppSettings {
  const AppSettings({required this.language, required this.keepScreenOn, required this.haptics});
  final String language;
  final bool keepScreenOn;
  final bool haptics;
}

class AppSettingsNotifier extends Notifier<AppSettings> {
  Prefs get _p => ref.read(prefsProvider);

  @override
  AppSettings build() {
    final p = ref.watch(prefsProvider);
    final s = AppSettings(language: p.language, keepScreenOn: p.keepScreenOn, haptics: p.haptics);
    unawaited(WakelockPlus.toggle(enable: s.keepScreenOn));
    return s;
  }

  Future<void> setLanguage(String v) async {
    await _p.setLanguage(v);
    state = AppSettings(language: v, keepScreenOn: state.keepScreenOn, haptics: state.haptics);
  }

  Future<void> setKeepScreenOn(bool v) async {
    await _p.setKeepScreenOn(v);
    await WakelockPlus.toggle(enable: v);
    state = AppSettings(language: state.language, keepScreenOn: v, haptics: state.haptics);
  }

  Future<void> setHaptics(bool v) async {
    await _p.setHaptics(v);
    state = AppSettings(language: state.language, keepScreenOn: state.keepScreenOn, haptics: v);
  }

  /// Vibración corta al mutear (si está activada).
  void tap() {
    if (state.haptics) unawaited(HapticFeedback.mediumImpact());
  }
}

final appSettingsProvider = NotifierProvider<AppSettingsNotifier, AppSettings>(AppSettingsNotifier.new);

// ───────────────────────── PCs emparejadas ─────────────────────────

class PcsState {
  const PcsState({this.pcs = const [], this.activeId, this.loaded = false});
  final List<PcLink> pcs;
  final String? activeId;
  final bool loaded;

  PcLink? get active {
    for (final p in pcs) {
      if (p.id == activeId) return p;
    }
    return null;
  }
}

class PcsNotifier extends Notifier<PcsState> {
  PcStore get _store => ref.read(pcStoreProvider);

  @override
  PcsState build() {
    unawaited(_load());
    return const PcsState();
  }

  Future<void> _load() async {
    final pcs = await _store.load();
    final last = await _store.lastId();
    state = PcsState(pcs: pcs, activeId: pcs.any((p) => p.id == last) ? last : null, loaded: true);
  }

  /// Guarda (o actualiza el token de) una PC y la deja activa.
  Future<void> add(PcLink link) async {
    final pcs = [...state.pcs.where((p) => p.id != link.id), link];
    state = PcsState(pcs: pcs, activeId: link.id, loaded: true);
    await _store.save(pcs);
    await _store.setLastId(link.id);
  }

  Future<void> select(String? id) async {
    state = PcsState(pcs: state.pcs, activeId: id, loaded: true);
    await _store.setLastId(id);
  }

  /// La PC cambió de dirección (otra IP por DHCP): misma PC y mismo token, host/puerto nuevos.
  Future<void> relocate(String oldId, PcLink moved) async {
    final pcs = [
      for (final p in state.pcs)
        if (p.id == oldId) moved else if (p.id != moved.id) p,
    ];
    final active = state.activeId == oldId ? moved.id : state.activeId;
    state = PcsState(pcs: pcs, activeId: active, loaded: true);
    await _store.save(pcs);
    await _store.setLastId(active);
  }

  Future<void> forget(String id) async {
    final pcs = state.pcs.where((p) => p.id != id).toList();
    final active = state.activeId == id ? null : state.activeId;
    state = PcsState(pcs: pcs, activeId: active, loaded: true);
    await _store.save(pcs);
    await _store.setLastId(active);
  }
}

final pcsProvider = NotifierProvider<PcsNotifier, PcsState>(PcsNotifier.new);

// ───────────────────────── Conexión con la PC activa ─────────────────────────

class RemoteView {
  const RemoteView({this.status = ConnStatus.stopped, this.state, this.attempt = 0, this.error});
  final ConnStatus status;

  /// Último estado conocido (se mantiene mientras reconecta, para no dejar la pantalla vacía).
  final RemoteState? state;
  final int attempt;

  /// Último error de una acción (para un aviso breve).
  final Object? error;

  RemoteView copyWith({ConnStatus? status, RemoteState? state, int? attempt, Object? error, bool clearError = false}) =>
      RemoteView(
        status: status ?? this.status,
        state: state ?? this.state,
        attempt: attempt ?? this.attempt,
        error: clearError ? null : (error ?? this.error),
      );
}

/// Vúmetros aparte del resto del estado: llegan a 20 Hz y solo los repintan sus `CustomPainter`
/// (sin reconstruir pantallas enteras).
final metersProvider = Provider<ValueNotifier<Meters>>((ref) {
  final n = ValueNotifier(Meters.zero);
  ref.onDispose(n.dispose);
  return n;
});

class RemoteController extends Notifier<RemoteView> {
  RemoteConnection? _conn;
  RemoteApi? _api;
  bool _micMeters = false;

  @override
  RemoteView build() {
    final link = ref.watch(pcsProvider.select((s) => s.active));
    ref.onDispose(_teardown);
    if (link == null) return const RemoteView();
    final api = _api = RemoteApi(link);
    final meters = ref.read(metersProvider);
    late final RemoteConnection conn;
    // Una conexión vieja (de antes de cambiar de PC) no debe tocar el estado nuevo.
    bool current() => ref.mounted && identical(_conn, conn);
    conn = _conn = RemoteConnection(
      link: link,
      onState: (s) {
        if (current()) state = state.copyWith(state: s);
      },
      onMeters: (m) {
        if (current()) meters.value = m;
      },
      onStatus: (st, attempt) {
        if (current()) state = state.copyWith(status: st, attempt: attempt);
      },
      isUnauthorized: () async => await api.probe() == 401,
      relocate: () => _relocate(link),
    );
    if (_micMeters) conn.setMicMeters(true);
    // Arranca después de `build` (no se puede tocar `state` dentro de build).
    scheduleMicrotask(conn.start);
    return const RemoteView(status: ConnStatus.connecting);
  }

  /// Busca la PC por mDNS con el nombre del QR. Si está en otra IP/puerto, guarda la dirección
  /// nueva: como `build` mira la PC activa, se rehace la conexión sola con el mismo token.
  Future<bool> _relocate(PcLink link) async {
    final found = await findPcByName(link.name);
    if (found == null || !ref.mounted || !isLanHost(found.host)) return false;
    if (found.host == link.host && found.port == link.port) return false;
    await ref.read(pcsProvider.notifier).relocate(link.id, link.copyWith(host: found.host, port: found.port));
    return true;
  }

  void _teardown() {
    final c = _conn;
    _conn = null;
    unawaited(c?.stop());
    _api?.close();
    _api = null;
  }

  /// La pantalla del micro está a la vista (solo ahí se mantiene despierto el micro de la PC).
  void setMicMeters(bool on) {
    _micMeters = on;
    _conn?.setMicMeters(on);
  }

  /// App en segundo plano: se suelta el WebSocket (batería, y que el micro no quede despierto).
  void pause() => unawaited(_conn?.stop());
  void resume() {
    final c = _conn;
    if (c != null && !c.isRunning) c.start();
  }

  /// Reintenta ya (botón «Reconectar»).
  void reconnect() => ref.invalidateSelf();

  /// Cambio con UI optimista: se aplica `optimistic` al estado local, se manda `call` y se adopta
  /// la respuesta del servidor. Si falla, vuelve el estado anterior y queda el error.
  Future<void> act(Future<RemoteState> Function(RemoteApi api) call, {void Function(Map<String, dynamic> json)? optimistic}) async {
    final api = _api;
    if (api == null) return;
    final before = state.state;
    if (optimistic != null && before != null) {
      state = state.copyWith(state: before.edit(optimistic), clearError: true);
    }
    try {
      final s = await call(api);
      if (!ref.mounted) return;
      state = state.copyWith(state: s, clearError: true);
    } on ApiException catch (e) {
      if (!ref.mounted) return;
      state = state.copyWith(state: before, error: e);
      if (e.unauthorized) state = state.copyWith(status: ConnStatus.unauthorized);
    } catch (e) {
      if (!ref.mounted) return;
      state = state.copyWith(state: before, error: e);
    }
  }

  /// Para faders: sin cambio optimista del estado (el fader ya muestra el valor del dedo).
  void fire(Future<RemoteState> Function(RemoteApi api) call) => unawaited(act(call));
}

final remoteProvider = NotifierProvider<RemoteController, RemoteView>(RemoteController.new);
