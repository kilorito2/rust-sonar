import 'dart:ui' show FontFeature;

import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/connection.dart';
import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../theme.dart';
import 'fader.dart';
import 'meter.dart';

String channelLabel(L l, String id) => switch (id) {
      'game' => l.channelGame,
      'chat' => l.channelChat,
      'media' => l.channelMedia,
      'aux' => l.channelAux,
      'mic' => l.channelMic,
      'master' => l.master,
      _ => id,
    };

/// Franja arriba cuando no hay conexión (o el token ya no vale).
class ConnectionBanner extends ConsumerWidget {
  const ConnectionBanner({super.key, required this.onRepair});
  final VoidCallback onRepair;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = L.of(context);
    final view = ref.watch(remoteProvider);
    final (String? text, Color color, bool canRetry) = switch (view.status) {
      ConnStatus.connected => (view.state?.paused == true ? l.pcPaused : null, SonarColors.warn, false),
      ConnStatus.connecting => (l.statusConnecting, SonarColors.text2, false),
      ConnStatus.reconnecting => (l.statusReconnecting, SonarColors.warn, true),
      ConnStatus.searching => (l.statusSearching, SonarColors.warn, false),
      ConnStatus.unauthorized => (l.statusUnauthorized, SonarColors.danger, false),
      ConnStatus.stopped => (l.statusStopped, SonarColors.text3, true),
    };
    return AnimatedSize(
      duration: const Duration(milliseconds: 200),
      child: text == null
          ? const SizedBox(width: double.infinity)
          : Material(
              color: color.withValues(alpha: 0.14),
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
                child: Row(children: [
                  if (view.status == ConnStatus.connecting || view.status == ConnStatus.reconnecting || view.status == ConnStatus.searching)
                    Padding(
                      padding: const EdgeInsets.only(right: 10),
                      child: SizedBox.square(dimension: 14, child: CircularProgressIndicator(strokeWidth: 2, color: color)),
                    )
                  else
                    Padding(padding: const EdgeInsets.only(right: 10), child: Icon(Icons.wifi_off_rounded, size: 18, color: color)),
                  Expanded(child: Text(text, style: TextStyle(color: SonarColors.text, fontSize: 13))),
                  if (canRetry) TextButton(onPressed: () => ref.read(remoteProvider.notifier).reconnect(), child: Text(l.reconnect)),
                  if (view.status == ConnStatus.unauthorized) TextButton(onPressed: onRepair, child: Text(l.repair)),
                ]),
              ),
            ),
    );
  }
}

/// Botón de silencio redondo (rojo cuando está silenciado).
class MuteButton extends StatelessWidget {
  const MuteButton({super.key, required this.muted, required this.onPressed, this.size = 44, this.mic = false});
  final bool muted;
  final VoidCallback onPressed;
  final double size;
  final bool mic;

  @override
  Widget build(BuildContext context) {
    final l = L.of(context);
    final icon = mic ? (muted ? Icons.mic_off_rounded : Icons.mic_rounded) : (muted ? Icons.volume_off_rounded : Icons.volume_up_rounded);
    return Semantics(
      button: true,
      toggled: muted,
      label: muted ? l.unmute : l.mute,
      child: AnimatedContainer(
        duration: const Duration(milliseconds: 160),
        width: size,
        height: size,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: muted ? SonarColors.danger.withValues(alpha: 0.18) : SonarColors.surface2,
          border: Border.all(color: muted ? SonarColors.danger : SonarColors.border, width: muted ? 2 : 1),
        ),
        child: Material(
          type: MaterialType.transparency,
          child: InkWell(
            customBorder: const CircleBorder(),
            onTap: onPressed,
            child: Icon(icon, size: size * 0.45, color: muted ? SonarColors.danger : SonarColors.text),
          ),
        ),
      ),
    );
  }
}

/// Tira de un canal: nombre, fader con vúmetro, porcentaje y mute.
class ChannelStrip extends ConsumerWidget {
  const ChannelStrip({
    super.key,
    required this.id,
    required this.label,
    required this.volume,
    required this.muted,
    required this.onVolume,
    required this.onMute,
    this.meterId,
    this.color,
  });

  final String id;
  final String label;
  final double volume;
  final bool muted;
  final void Function(double) onVolume;
  final VoidCallback onMute;
  final String? meterId;
  final Color? color;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final c = color ?? SonarColors.channel(id);
    final meters = ref.watch(metersProvider);
    return Column(children: [
      Icon(channelIcon(id), color: c, size: 20),
      const SizedBox(height: 4),
      Text(label, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 13)),
      const SizedBox(height: 8),
      Expanded(
        child: Row(mainAxisAlignment: MainAxisAlignment.center, children: [
          SizedBox(width: 44, child: Fader(value: volume, color: c, dimmed: muted, onSend: onVolume)),
          const SizedBox(width: 4),
          SizedBox(width: 6, child: MeterBar(meters: meters, id: meterId ?? id, thickness: 6)),
        ]),
      ),
      const SizedBox(height: 6),
      Text('${(volume * 100).round()}%', style: const TextStyle(color: SonarColors.text2, fontSize: 12, fontFeatures: [FontFeature.tabularFigures()])),
      const SizedBox(height: 8),
      MuteButton(muted: muted, onPressed: onMute),
    ]);
  }
}

/// Tarjeta con título (para las pantallas de lista).
class SectionCard extends StatelessWidget {
  const SectionCard({super.key, required this.child, this.title, this.icon, this.color});
  final Widget child;
  final String? title;
  final IconData? icon;
  final Color? color;

  @override
  Widget build(BuildContext context) {
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (title != null) ...[
            Row(children: [
              if (icon != null) ...[Icon(icon, size: 18, color: color ?? SonarColors.text2), const SizedBox(width: 8)],
              Text(title!, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15)),
            ]),
            const SizedBox(height: 12),
          ],
          child,
        ]),
      ),
    );
  }
}

/// Aviso breve cuando falla una acción.
void listenForErrors(WidgetRef ref, BuildContext context) {
  ref.listen<RemoteView>(remoteProvider, (prev, next) {
    if (next.error != null && prev?.error != next.error) {
      ScaffoldMessenger.of(context)
        ..hideCurrentSnackBar()
        ..showSnackBar(SnackBar(content: Text(L.of(context).actionFailed)));
    }
  });
}
