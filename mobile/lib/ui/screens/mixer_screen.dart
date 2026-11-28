import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/models.dart';
import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../widgets/chatmix.dart';
import '../widgets/common.dart';

/// Pantalla principal: ChatMix arriba y las tiras de Game, Chat, Media, Aux y Master.
/// En vertical las tiras ocupan todo el alto; en horizontal, igual pero más anchas.
class MixerScreen extends ConsumerWidget {
  const MixerScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = L.of(context);
    final s = ref.watch(remoteProvider.select((v) => v.state));
    if (s == null) return const Center(child: CircularProgressIndicator());
    final ctl = ref.read(remoteProvider.notifier);
    final settings = ref.read(appSettingsProvider.notifier);

    Widget strip(String id) {
      final c = s.channel(id);
      if (c == null) return const SizedBox.shrink();
      return ChannelStrip(
        id: id,
        label: channelLabel(l, id),
        volume: c.volume,
        muted: c.muted,
        onVolume: (v) => ctl.fire((api) => api.channel(id, volume: v)),
        onMute: () {
          settings.tap();
          ctl.act((api) => api.channel(id, muted: !c.muted), optimistic: (j) {
            for (final ch in (j['channels'] as List)) {
              if (ch['id'] == id) ch['muted'] = !c.muted;
            }
          });
        },
      );
    }

    final master = ChannelStrip(
      id: 'master',
      label: l.master,
      volume: s.master.volume,
      muted: s.master.muted,
      onVolume: (v) => ctl.fire((api) => api.master(volume: v)),
      onMute: () {
        settings.tap();
        ctl.act((api) => api.master(muted: !s.master.muted), optimistic: (j) => j['master']['muted'] = !s.master.muted);
      },
    );

    return Padding(
      padding: const EdgeInsets.fromLTRB(12, 12, 12, 16),
      child: Column(children: [
        ChatMixBar(
          value: s.chatmix,
          enabled: s.chatmixEnabled,
          onSend: (v) => ctl.fire((api) => api.chatmix(value: v)),
          onToggle: (on) => ctl.act((api) => api.chatmix(enabled: on), optimistic: (j) => j['chatmix']['enabled'] = on),
        ),
        const SizedBox(height: 12),
        Expanded(
          child: Card(
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 14, horizontal: 6),
              child: Row(children: [
                for (final id in kChannels) Expanded(child: strip(id)),
                const VerticalDivider(width: 12),
                Expanded(child: master),
              ]),
            ),
          ),
        ),
      ]),
    );
  }
}
