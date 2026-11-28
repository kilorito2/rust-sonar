import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/models.dart';
import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../theme.dart';
import '../widgets/common.dart';

/// Apps que están sonando en la PC y a qué canal van; tocar un canal la mueve.
class AppsScreen extends ConsumerWidget {
  const AppsScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = L.of(context);
    final s = ref.watch(remoteProvider.select((v) => v.state));
    if (s == null) return const Center(child: CircularProgressIndicator());
    final ctl = ref.read(remoteProvider.notifier);
    if (s.apps.isEmpty) {
      return Center(
        child: Padding(
          padding: const EdgeInsets.all(32),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            const Icon(Icons.apps_rounded, size: 48, color: SonarColors.text3),
            const SizedBox(height: 12),
            Text(l.appsEmpty, textAlign: TextAlign.center, style: const TextStyle(color: SonarColors.text2)),
          ]),
        ),
      );
    }
    return ListView.separated(
      padding: const EdgeInsets.all(16),
      itemCount: s.apps.length,
      separatorBuilder: (_, _) => const SizedBox(height: 10),
      itemBuilder: (context, i) {
        final app = s.apps[i];
        return Card(
          child: Padding(
            padding: const EdgeInsets.all(12),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Row(children: [
                Icon(Icons.apps_rounded, color: SonarColors.channel(app.channel), size: 20),
                const SizedBox(width: 8),
                Expanded(child: Text(app.name, style: const TextStyle(fontWeight: FontWeight.w600))),
                if (!app.ok)
                  Tooltip(message: l.appError, child: const Icon(Icons.error_outline_rounded, color: SonarColors.danger, size: 18)),
              ]),
              const SizedBox(height: 10),
              SizedBox(
                width: double.infinity,
                child: SegmentedButton<String>(
                  showSelectedIcon: false,
                  segments: [
                    for (final id in kChannels)
                      ButtonSegment(value: id, icon: Icon(channelIcon(id), size: 18), tooltip: channelLabel(l, id)),
                  ],
                  selected: {app.channel},
                  onSelectionChanged: (sel) {
                    final ch = sel.first;
                    ctl.act((api) => api.appChannel(app.name, ch), optimistic: (j) {
                      for (final a in (j['apps'] as List)) {
                        if (a['name'] == app.name) a['channel'] = ch;
                      }
                    });
                  },
                ),
              ),
            ]),
          ),
        );
      },
    );
  }
}
