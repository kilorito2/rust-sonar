import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/models.dart';
import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../theme.dart';
import '../widgets/common.dart';

/// Ecualizador v1: elegir un preset por canal (sin editor de bandas).
class EqScreen extends ConsumerWidget {
  const EqScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = L.of(context);
    final s = ref.watch(remoteProvider.select((v) => v.state));
    if (s == null) return const Center(child: CircularProgressIndicator());
    final ctl = ref.read(remoteProvider.notifier);
    final english = Localizations.localeOf(context).languageCode == 'en';
    String label(String name) => english ? (kBuiltinPresetsEn[name] ?? name) : name;

    final targets = [...kChannels, 'mic'];
    return ListView.separated(
      padding: const EdgeInsets.all(16),
      itemCount: targets.length + 1,
      separatorBuilder: (_, _) => const SizedBox(height: 12),
      itemBuilder: (context, i) {
        if (i == 0) return Text(l.eqHint, style: const TextStyle(color: SonarColors.text3, fontSize: 13));
        final t = targets[i - 1];
        final (String? active, bool modified) = t == 'mic' ? (s.mic.preset, s.mic.presetModified) : (s.channel(t)?.preset, s.channel(t)?.presetModified ?? false);
        final presets = s.presets[t] ?? const <String>[];
        final color = SonarColors.channel(t);
        return SectionCard(
          title: channelLabel(l, t),
          icon: channelIcon(t),
          color: color,
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
            if (modified && active != null)
              Padding(
                padding: const EdgeInsets.only(bottom: 8),
                child: Text(l.presetModified(label(active)), style: const TextStyle(color: SonarColors.warn, fontSize: 12)),
              ),
            Wrap(spacing: 8, runSpacing: 8, children: [
              for (final p in presets)
                ChoiceChip(
                  label: Text(label(p)),
                  selected: p == active && !modified,
                  selectedColor: color.withValues(alpha: 0.22),
                  side: BorderSide(color: p == active ? color : SonarColors.border),
                  onSelected: (_) => ctl.act((api) => api.preset(t, p), optimistic: (j) {
                    if (t == 'mic') {
                      j['mic']['preset'] = p;
                      j['mic']['preset_modified'] = false;
                    } else {
                      for (final ch in (j['channels'] as List)) {
                        if (ch['id'] == t) {
                          ch['preset'] = p;
                          ch['preset_modified'] = false;
                        }
                      }
                    }
                  }),
                ),
            ]),
          ]),
        );
      },
    );
  }
}
