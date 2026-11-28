import 'dart:async';

/// Limita cuántas veces se manda un valor que cambia muy seguido (un fader arrastrado):
/// como mucho uno cada [interval], y siempre el último.
///
/// - `push(v)`: si no se mandó nada en el último intervalo, lo manda ya; si no, lo guarda y lo
///   manda al terminar el intervalo (solo el más reciente).
/// - `flush()`: al soltar el dedo, manda ya el pendiente (si lo hay).
///
/// Solo usa `Timer` (sin relojes propios) para poder probarlo con `fake_async`.
class Throttler<T> {
  Throttler({required this.send, this.interval = const Duration(milliseconds: 50)});

  final void Function(T value) send;
  final Duration interval;

  /// Mientras corre, no se manda nada directamente: el valor queda pendiente.
  Timer? _cooldown;
  T? _pending;
  bool _hasPending = false;

  bool get hasPending => _hasPending;

  void push(T value) {
    if (_cooldown == null) {
      _emit(value);
    } else {
      _pending = value;
      _hasPending = true;
    }
  }

  void _emit(T value) {
    _hasPending = false;
    _pending = null;
    _cooldown?.cancel();
    _cooldown = Timer(interval, _onCooldownEnd);
    send(value);
  }

  void _onCooldownEnd() {
    _cooldown = null;
    if (_hasPending) _emit(_pending as T);
  }

  /// Manda ya lo pendiente (al soltar el fader). No hace nada si no hay nada pendiente.
  void flush() {
    if (_hasPending) _emit(_pending as T);
  }

  void dispose() {
    _cooldown?.cancel();
    _cooldown = null;
    _hasPending = false;
    _pending = null;
  }
}
