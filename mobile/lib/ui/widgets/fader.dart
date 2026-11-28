import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter/services.dart';

import '../../core/throttle.dart';
import '../theme.dart';

/// Fader vertical (o horizontal) con UI optimista:
///
/// - Mientras el dedo arrastra, muestra el valor del dedo e **ignora** lo que llegue del servidor
///   (no pisa el fader).
/// - Manda como mucho un valor cada 50 ms ([Throttler]) y siempre el último al soltar.
/// - Después de soltar, sigue mostrando su valor un momento ([_hold]) hasta que el estado del
///   servidor lo confirme, para que no «salte» hacia atrás.
class Fader extends StatefulWidget {
  const Fader({
    super.key,
    required this.value,
    required this.onSend,
    required this.color,
    this.vertical = true,
    this.dimmed = false,
    this.thickness = 44,
  });

  /// Valor del servidor (0…1).
  final double value;

  /// Se llama con el valor a mandar (ya limitado a uno cada 50 ms).
  final void Function(double value) onSend;
  final Color color;
  final bool vertical;
  final bool dimmed;
  final double thickness;

  @override
  State<Fader> createState() => _FaderState();
}

class _FaderState extends State<Fader> {
  static const _hold = Duration(milliseconds: 800);

  late final Throttler<double> _throttle = Throttler<double>(send: (v) => widget.onSend(v));
  double? _local;
  bool _dragging = false;
  Timer? _release;

  double get _shown => _local ?? widget.value;

  @override
  void didUpdateWidget(Fader old) {
    super.didUpdateWidget(old);
    // Llegó el valor del servidor igual al nuestro: ya no hace falta sostenerlo.
    if (!_dragging && _local != null && (widget.value - _local!).abs() < 0.005) {
      _release?.cancel();
      _local = null;
    }
  }

  void _set(Offset pos, Size size) {
    final f = widget.vertical ? 1 - pos.dy / size.height : pos.dx / size.width;
    final v = f.clamp(0.0, 1.0);
    if (v == _local) return;
    setState(() => _local = v);
    _throttle.push(v);
  }

  void _start(Offset pos, Size size) {
    _release?.cancel();
    _dragging = true;
    _set(pos, size);
  }

  void _end() {
    _dragging = false;
    _throttle.flush();
    _release?.cancel();
    _release = Timer(_hold, () {
      if (mounted) setState(() => _local = null);
    });
  }

  @override
  void dispose() {
    _throttle.dispose();
    _release?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return Semantics(
      slider: true,
      value: '${(_shown * 100).round()}%',
      increasedValue: '${((_shown + 0.05).clamp(0.0, 1.0) * 100).round()}%',
      decreasedValue: '${((_shown - 0.05).clamp(0.0, 1.0) * 100).round()}%',
      onIncrease: () => widget.onSend((_shown + 0.05).clamp(0.0, 1.0)),
      onDecrease: () => widget.onSend((_shown - 0.05).clamp(0.0, 1.0)),
      child: LayoutBuilder(builder: (context, c) {
        final size = Size(c.maxWidth, c.maxHeight);
        return GestureDetector(
          behavior: HitTestBehavior.opaque,
          onVerticalDragStart: widget.vertical ? (d) => _start(d.localPosition, size) : null,
          onVerticalDragUpdate: widget.vertical ? (d) => _set(d.localPosition, size) : null,
          onVerticalDragEnd: widget.vertical ? (_) => _end() : null,
          onHorizontalDragStart: widget.vertical ? null : (d) => _start(d.localPosition, size),
          onHorizontalDragUpdate: widget.vertical ? null : (d) => _set(d.localPosition, size),
          onHorizontalDragEnd: widget.vertical ? null : (_) => _end(),
          onTapDown: (d) => _start(d.localPosition, size),
          onTapUp: (_) => _end(),
          onDoubleTap: () {
            // Doble toque: 100 %, como en escritorio.
            unawaited(HapticFeedback.selectionClick());
            setState(() => _local = 1);
            widget.onSend(1);
            _end();
          },
          child: TweenAnimationBuilder<double>(
            // Movimiento suave cuando cambia desde fuera (otro dispositivo, teclas de volumen);
            // inmediato mientras se arrastra.
            tween: Tween(end: _shown),
            duration: _dragging ? Duration.zero : const Duration(milliseconds: 140),
            curve: Curves.easeOutCubic,
            builder: (context, v, _) => CustomPaint(
              size: size,
              painter: _FaderPainter(v, widget.color, widget.vertical, widget.dimmed, _dragging),
            ),
          ),
        );
      }),
    );
  }
}

class _FaderPainter extends CustomPainter {
  _FaderPainter(this.value, this.color, this.vertical, this.dimmed, this.active);
  final double value;
  final Color color;
  final bool vertical;
  final bool dimmed;
  final bool active;

  @override
  void paint(Canvas canvas, Size size) {
    const trackW = 8.0;
    const knob = Size(40, 20);
    final c = dimmed ? color.withValues(alpha: 0.35) : color;
    final len = vertical ? size.height : size.width;
    final pad = knob.height / 2;
    final usable = len - 2 * pad;
    final pos = pad + usable * (vertical ? 1 - value : value);
    final center = vertical ? size.width / 2 : size.height / 2;

    final track = vertical
        ? Rect.fromCenter(center: Offset(center, len / 2), width: trackW, height: usable)
        : Rect.fromCenter(center: Offset(len / 2, center), width: usable, height: trackW);
    canvas.drawRRect(RRect.fromRectAndRadius(track, const Radius.circular(4)), Paint()..color = SonarColors.surface3);
    final fill = vertical
        ? Rect.fromLTRB(track.left, pos, track.right, track.bottom)
        : Rect.fromLTRB(track.left, track.top, pos, track.bottom);
    canvas.drawRRect(RRect.fromRectAndRadius(fill, const Radius.circular(4)), Paint()..color = c);

    final knobRect = vertical
        ? Rect.fromCenter(center: Offset(center, pos), width: knob.width, height: knob.height)
        : Rect.fromCenter(center: Offset(pos, center), width: knob.height, height: knob.width);
    final rr = RRect.fromRectAndRadius(knobRect, const Radius.circular(6));
    canvas.drawRRect(rr.shift(const Offset(0, 2)), Paint()..color = Colors.black.withValues(alpha: 0.35));
    canvas.drawRRect(rr, Paint()..color = active ? SonarColors.text : const Color(0xFFD5DAE3));
    final line = Paint()
      ..color = c
      ..strokeWidth = 2;
    if (vertical) {
      canvas.drawLine(Offset(knobRect.left + 8, pos), Offset(knobRect.right - 8, pos), line);
    } else {
      canvas.drawLine(Offset(pos, knobRect.top + 8), Offset(pos, knobRect.bottom - 8), line);
    }
  }

  @override
  bool shouldRepaint(_FaderPainter o) =>
      o.value != value || o.color != color || o.vertical != vertical || o.dimmed != dimmed || o.active != active;
}
