import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/models.dart';
import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../theme.dart';
import '../widgets/common.dart';
import '../widgets/fader.dart';

/// Modo streamer: para cada canal, lo que oyes tú (personal) y lo que oye tu público (stream).
class StreamerScreen extends ConsumerWidget {
  const StreamerScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = L.of(context);
    final s = ref.watch(remoteProvider.select((v) => v.state));
    if (s == null) return const Center(child: CircularProgressIndicator());
    final ctl = ref.read(remoteProvider.notifier);
    final st = s.streamer;

    Widget row({required String id, required String label, required double personal, required bool personalMuted, required double stream, required bool streamMuted, required void Function(double) onPersonal, required void Function(double) onStream, required VoidCallback onStreamMute}) {
      final color = SonarColors.channel(id);
      return SectionCard(
        title: label,
        icon: channelIcon(id),
        color: color,
        child: Column(children: [
          _line(context, Icons.headphones_rounded, l.personal, personal, color, personalMuted, onPersonal),
          const SizedBox(height: 4),
          Row(children: [
            Expanded(child: _line(context, Icons.podcasts_rounded, l.stream, stream, SonarColors.stream, streamMuted || !st.enabled, onStream)),
            const SizedBox(width: 8),
            MuteButton(muted: streamMuted, size: 38, onPressed: onStreamMute),
          ]),
        ]),
      );
    }

    return ListView(padding: const EdgeInsets.all(16), children: [
      Card(
        child: SwitchListTile(
          value: st.enabled,
          onChanged: st.available ? (on) => ctl.act((api) => api.streamer(enabled: on), optimistic: (j) => j['streamer']['enabled'] = on) : null,
          title: Text(l.streamerEnabled),
          subtitle: Text(st.available ? l.streamerHint : l.streamerUnavailable),
          secondary: const Icon(Icons.podcasts_rounded, color: SonarColors.stream),
        ),
      ),
      const SizedBox(height: 12),
      SectionCard(
        title: l.streamMix,
        icon: Icons.podcasts_rounded,
        color: SonarColors.stream,
        child: Row(children: [
          Expanded(child: _line(context, Icons.podcasts_rounded, l.stream, st.volume, SonarColors.stream, st.muted || !st.enabled, (v) => ctl.fire((api) => api.streamer(volume: v)))),
          const SizedBox(width: 8),
          MuteButton(
            muted: st.muted,
            size: 38,
            onPressed: () {
              ref.read(appSettingsProvider.notifier).tap();
              ctl.act((api) => api.streamer(muted: !st.muted), optimistic: (j) => j['streamer']['muted'] = !st.muted);
            },
          ),
        ]),
      ),
      for (final id in kChannels) ...[
        const SizedBox(height: 12),
        Builder(builder: (context) {
          final c = s.channel(id);
          final sends = st.channels.where((x) => x.id == id).toList();
          final send = sends.isEmpty ? null : sends.first;
          if (c == null || send == null) return const SizedBox.shrink();
          return row(
            id: id,
            label: channelLabel(l, id),
            personal: c.volume,
            personalMuted: c.muted,
            stream: send.volume,
            streamMuted: send.muted,
            onPersonal: (v) => ctl.fire((api) => api.channel(id, volume: v)),
            onStream: (v) => ctl.fire((api) => api.streamSend(id, volume: v)),
            onStreamMute: () {
              ref.read(appSettingsProvider.notifier).tap();
              ctl.act((api) => api.streamSend(id, muted: !send.muted), optimistic: (j) {
                for (final x in (j['streamer']['channels'] as List)) {
                  if (x['id'] == id) x['muted'] = !send.muted;
                }
              });
            },
          );
        }),
      ],
      const SizedBox(height: 12),
      row(
        id: 'mic',
        label: l.micToStream,
        personal: s.mic.volume,
        personalMuted: s.mic.muted,
        stream: st.mic.volume,
        streamMuted: st.mic.muted,
        onPersonal: (v) => ctl.fire((api) => api.mic(volume: v)),
        onStream: (v) => ctl.fire((api) => api.streamSend('mic', volume: v)),
        onStreamMute: () => ctl.act((api) => api.streamSend('mic', muted: !st.mic.muted), optimistic: (j) => j['streamer']['mic']['muted'] = !st.mic.muted),
      ),
    ]);
  }

  Widget _line(BuildContext context, IconData icon, String label, double value, Color color, bool dimmed, void Function(double) onSend) {
    return Row(children: [
      Icon(icon, size: 18, color: SonarColors.text2),
      const SizedBox(width: 6),
      SizedBox(width: 64, child: Text(label, style: const TextStyle(color: SonarColors.text2, fontSize: 12))),
      Expanded(child: SizedBox(height: 40, child: Fader(value: value, color: color, vertical: false, dimmed: dimmed, onSend: onSend))),
      SizedBox(width: 40, child: Text('${(value * 100).round()}%', textAlign: TextAlign.end, style: const TextStyle(fontSize: 12))),
    ]);
  }
}
