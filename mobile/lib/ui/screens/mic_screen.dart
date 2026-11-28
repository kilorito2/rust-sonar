import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../theme.dart';
import '../widgets/common.dart';
import '../widgets/fader.dart';
import '../widgets/meter.dart';

/// Micrófono: botón de silencio enorme, supresión de ruido y vúmetro. Mientras esta pantalla está
/// a la vista, HomeScreen pide `subscribe mic_meters:true` (y `false` al salir).
class MicScreen extends ConsumerWidget {
  const MicScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = L.of(context);
    final s = ref.watch(remoteProvider.select((v) => v.state));
    if (s == null) return const Center(child: CircularProgressIndicator());
    final ctl = ref.read(remoteProvider.notifier);
    final mic = s.mic;
    final meters = ref.watch(metersProvider);

    void toggleMute() {
      ref.read(appSettingsProvider.notifier).tap();
      ctl.act((api) => api.mic(muted: !mic.muted), optimistic: (j) => j['mic']['muted'] = !mic.muted);
    }

    return LayoutBuilder(builder: (context, c) {
      final big = (c.biggest.shortestSide * 0.55).clamp(140.0, 260.0);
      return ListView(padding: const EdgeInsets.all(16), children: [
        if (!mic.enabled)
          Padding(
            padding: const EdgeInsets.only(bottom: 12),
            child: Card(
              color: SonarColors.warn.withValues(alpha: 0.12),
              child: ListTile(leading: const Icon(Icons.info_outline_rounded, color: SonarColors.warn), title: Text(l.micDisabled)),
            ),
          ),
        const SizedBox(height: 8),
        Center(
          child: Semantics(
            button: true,
            toggled: mic.muted,
            label: mic.muted ? l.unmute : l.mute,
            child: GestureDetector(
              onTap: toggleMute,
              child: AnimatedContainer(
                duration: const Duration(milliseconds: 200),
                width: big,
                height: big,
                decoration: BoxDecoration(
                  shape: BoxShape.circle,
                  color: mic.muted ? SonarColors.danger.withValues(alpha: 0.18) : SonarColors.mic.withValues(alpha: 0.14),
                  border: Border.all(color: mic.muted ? SonarColors.danger : SonarColors.mic, width: 3),
                ),
                child: Icon(mic.muted ? Icons.mic_off_rounded : Icons.mic_rounded, size: big * 0.42, color: mic.muted ? SonarColors.danger : SonarColors.mic),
              ),
            ),
          ),
        ),
        const SizedBox(height: 12),
        Center(
          child: Text(
            mic.muted ? l.micMuted : l.micLive,
            style: TextStyle(fontSize: 18, fontWeight: FontWeight.w600, color: mic.muted ? SonarColors.danger : SonarColors.text),
          ),
        ),
        Center(child: Text(l.micTapToMute, style: const TextStyle(color: SonarColors.text3, fontSize: 12))),
        const SizedBox(height: 20),
        SectionCard(
          title: l.micLevel,
          icon: Icons.graphic_eq_rounded,
          color: SonarColors.mic,
          child: Column(children: [
            SizedBox(height: 10, child: MeterBar(meters: meters, id: 'mic', vertical: false, thickness: 10)),
            const SizedBox(height: 16),
            Row(children: [
              const Icon(Icons.volume_down_rounded, color: SonarColors.text2),
              Expanded(
                child: SizedBox(
                  height: 40,
                  child: Fader(
                    value: mic.volume,
                    color: SonarColors.mic,
                    vertical: false,
                    dimmed: mic.muted,
                    onSend: (v) => ctl.fire((api) => api.mic(volume: v)),
                  ),
                ),
              ),
              SizedBox(width: 44, child: Text('${(mic.volume * 100).round()}%', textAlign: TextAlign.end)),
            ]),
          ]),
        ),
        const SizedBox(height: 12),
        Card(
          child: SwitchListTile(
            value: mic.noiseSuppression,
            onChanged: (on) => ctl.act((api) => api.mic(noiseSuppression: on), optimistic: (j) => j['mic']['noise_suppression'] = on),
            title: Text(l.noiseSuppression),
            subtitle: Text(l.noiseSuppressionHint),
            secondary: const Icon(Icons.auto_awesome_rounded, color: SonarColors.accent),
          ),
        ),
      ]);
    });
  }
}
