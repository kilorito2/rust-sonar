import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../theme.dart';
import 'pair_screen.dart';

/// Ajustes de la app: PC conectada (cambiar / olvidar), idioma, pantalla encendida y vibración.
class SettingsScreen extends ConsumerWidget {
  const SettingsScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l = L.of(context);
    final pc = ref.watch(pcsProvider.select((s) => s.active));
    final settings = ref.watch(appSettingsProvider);
    final notifier = ref.read(appSettingsProvider.notifier);

    return Scaffold(
      appBar: AppBar(title: Text(l.settingsTitle)),
      body: ListView(padding: const EdgeInsets.all(16), children: [
        if (pc != null)
          Card(
            child: Column(children: [
              ListTile(
                leading: const Icon(Icons.computer_rounded, color: SonarColors.accent),
                title: Text(pc.name),
                subtitle: Text(l.connectedTo('${pc.host}:${pc.port}')),
              ),
              const Divider(),
              ListTile(
                leading: const Icon(Icons.swap_horiz_rounded),
                title: Text(l.changePc),
                onTap: () => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const PairScreen())),
              ),
              ListTile(
                leading: const Icon(Icons.delete_outline_rounded, color: SonarColors.danger),
                title: Text(l.forget, style: const TextStyle(color: SonarColors.danger)),
                onTap: () async {
                  final ok = await showDialog<bool>(
                    context: context,
                    builder: (ctx) => AlertDialog(
                      title: Text(l.forget),
                      content: Text(l.forgetConfirm(pc.name)),
                      actions: [
                        TextButton(onPressed: () => Navigator.pop(ctx, false), child: Text(l.cancel)),
                        FilledButton(onPressed: () => Navigator.pop(ctx, true), child: Text(l.forget)),
                      ],
                    ),
                  );
                  if (ok == true) {
                    await ref.read(pcsProvider.notifier).forget(pc.id);
                    if (context.mounted) Navigator.of(context).popUntil((r) => r.isFirst);
                  }
                },
              ),
            ]),
          ),
        const SizedBox(height: 12),
        Card(
          child: Column(children: [
            ListTile(
              leading: const Icon(Icons.translate_rounded),
              title: Text(l.language),
              trailing: DropdownButton<String>(
                value: settings.language,
                underline: const SizedBox.shrink(),
                items: [
                  DropdownMenuItem(value: 'system', child: Text(l.languageSystem)),
                  const DropdownMenuItem(value: 'es', child: Text('Español')),
                  const DropdownMenuItem(value: 'en', child: Text('English')),
                ],
                onChanged: (v) {
                  if (v != null) notifier.setLanguage(v);
                },
              ),
            ),
            const Divider(),
            SwitchListTile(
              secondary: const Icon(Icons.light_mode_rounded),
              title: Text(l.keepScreenOn),
              subtitle: Text(l.keepScreenOnHint),
              value: settings.keepScreenOn,
              onChanged: notifier.setKeepScreenOn,
            ),
            SwitchListTile(
              secondary: const Icon(Icons.vibration_rounded),
              title: Text(l.haptics),
              subtitle: Text(l.hapticsHint),
              value: settings.haptics,
              onChanged: notifier.setHaptics,
            ),
          ]),
        ),
        const SizedBox(height: 16),
        Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
          const Icon(Icons.lock_outline_rounded, size: 16, color: SonarColors.text3),
          const SizedBox(width: 8),
          Expanded(child: Text(l.securityNote, style: const TextStyle(color: SonarColors.text3, fontSize: 12))),
        ]),
      ]),
    );
  }
}
