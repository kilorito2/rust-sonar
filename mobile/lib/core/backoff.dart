import 'dart:math' as math;

/// Espera entre reintentos de conexión: exponencial con tope y un poco de azar (para que varios
/// celulares no reintenten todos a la vez).
class Backoff {
  Backoff({
    this.initial = const Duration(milliseconds: 500),
    this.max = const Duration(seconds: 15),
    this.factor = 2.0,
    this.jitter = 0.2,
    math.Random? random,
  }) : _random = random ?? math.Random();

  final Duration initial;
  final Duration max;
  final double factor;

  /// Fracción de azar (±). 0 = sin azar (tests).
  final double jitter;
  final math.Random _random;
  int _attempt = 0;

  int get attempt => _attempt;

  /// Próxima espera (y cuenta un intento más).
  Duration next() {
    final base = initial.inMilliseconds * math.pow(factor, _attempt);
    _attempt++;
    final capped = math.min(base.toDouble(), max.inMilliseconds.toDouble());
    final spread = jitter == 0 ? 0.0 : (_random.nextDouble() * 2 - 1) * jitter;
    return Duration(milliseconds: (capped * (1 + spread)).round());
  }

  void reset() => _attempt = 0;
}
