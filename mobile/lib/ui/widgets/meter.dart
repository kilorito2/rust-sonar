import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:flutter/scheduler.dart';

import '../../core/models.dart';
import '../theme.dart';

/// Vúmetro que sigue a [meters] (20 Hz desde la PC) suavizado a la tasa de refresco de la
/// pantalla: sube rápido y baja lento, como uno de verdad. Solo repinta su `CustomPainter` y el
/// `Ticker` se apaga cuando la barra ya llegó a su valor.
class MeterBar extends StatefulWidget {
  const MeterBar({super.key, required this.meters, required this.id, this.vertical = true, this.thickness = 8});

  final ValueNotifier<Meters> meters;

  /// 'game' | 'chat' | 'media' | 'aux' | 'master' | 'mic' | 'stream'
  final String id;
  final bool vertical;
  final double thickness;

  @override
  State<MeterBar> createState() => _MeterBarState();
}

class _MeterBarState extends State<MeterBar> with SingleTickerProviderStateMixin {
  final _shown = ValueNotifier<double>(0);
  late final Ticker _ticker = createTicker(_onTick);
  double _target = 0;
  Duration _last = Duration.zero;

  @override
  void initState() {
    super.initState();
    widget.meters.addListener(_onMeters);
  }

  @override
  void didUpdateWidget(MeterBar old) {
    super.didUpdateWidget(old);
    if (old.meters != widget.meters) {
      old.meters.removeListener(_onMeters);
      widget.meters.addListener(_onMeters);
    }
  }

  void _onMeters() {
    _target = meterFraction(widget.meters.value.of(widget.id));
    if (!_ticker.isActive && (_target - _shown.value).abs() > 0.002) {
      _last = Duration.zero;
      _ticker.start();
    }
  }

  void _onTick(Duration elapsed) {
    final dt = _last == Duration.zero ? 1 / 60 : (elapsed - _last).inMicroseconds / 1e6;
    _last = elapsed;
    final v = _shown.value;
    // Constantes de tiempo: ataque ~25 ms, caída ~250 ms.
    final tau = _target > v ? 0.025 : 0.25;
    final k = 1 - math.exp(-dt / tau);
    final next = v + (_target - v) * k;
    if ((next - _target).abs() < 0.002) {
      _shown.value = _target;
      _ticker.stop();
    } else {
      _shown.value = next;
    }
  }

  @override
  void dispose() {
    widget.meters.removeListener(_onMeters);
    _ticker.dispose();
    _shown.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return RepaintBoundary(
      child: CustomPaint(
        size: widget.vertical ? Size(widget.thickness, double.infinity) : Size(double.infinity, widget.thickness),
        painter: _MeterPainter(_shown, widget.vertical),
      ),
    );
  }
}

class _MeterPainter extends CustomPainter {
  _MeterPainter(this.value, this.vertical) : super(repaint: value);
  final ValueNotifier<double> value;
  final bool vertical;

  @override
  void paint(Canvas canvas, Size size) {
    final r = Radius.circular((vertical ? size.width : size.height) / 2);
    final track = RRect.fromRectAndRadius(Offset.zero & size, r);
    canvas.drawRRect(track, Paint()..color = SonarColors.surface3);
    final f = value.value.clamp(0.0, 1.0);
    if (f <= 0) return;
    final Rect fill = vertical
        ? Rect.fromLTWH(0, size.height * (1 - f), size.width, size.height * f)
        : Rect.fromLTWH(0, 0, size.width * f, size.height);
    // Verde → ámbar → rojo como los LED del escritorio (-60…0 dB).
    final shader = LinearGradient(
      begin: vertical ? Alignment.bottomCenter : Alignment.centerLeft,
      end: vertical ? Alignment.topCenter : Alignment.centerRight,
      colors: const [SonarColors.ok, SonarColors.ok, SonarColors.warn, SonarColors.danger],
      stops: const [0, 0.7, 0.88, 1],
    ).createShader(Offset.zero & size);
    canvas.save();
    canvas.clipRRect(track);
    canvas.drawRect(fill, Paint()..shader = shader);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_MeterPainter old) => old.vertical != vertical || old.value != value;
}
