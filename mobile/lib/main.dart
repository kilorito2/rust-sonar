import 'package:material_ui/material_ui.dart';
import 'package:cupertino_ui/cupertino_ui.dart' show GlobalCupertinoLocalizations;
import 'package:flutter_localizations/flutter_localizations.dart' show GlobalWidgetsLocalizations;
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'core/storage.dart';
import 'l10n/app_localizations.dart';
import 'state/providers.dart';
import 'ui/screens/home_screen.dart';
import 'ui/screens/pair_screen.dart';
import 'ui/theme.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final prefs = await Prefs.load();
  runApp(ProviderScope(overrides: [prefsProvider.overrideWithValue(prefs)], child: const SonarRemoteApp()));
}

class SonarRemoteApp extends ConsumerWidget {
  const SonarRemoteApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final language = ref.watch(appSettingsProvider.select((s) => s.language));
    return MaterialApp(
      title: 'Rust Sonar Remote',
      debugShowCheckedModeBanner: false,
      theme: sonarTheme(),
      darkTheme: sonarTheme(),
      themeMode: ThemeMode.dark,
      locale: language == 'system' ? null : Locale(language),
      localizationsDelegates: const [
        L.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
      ],
      supportedLocales: L.supportedLocales,
      home: const _Root(),
    );
  }
}

/// Sin PC elegida → emparejar; con PC → mezclador.
class _Root extends ConsumerWidget {
  const _Root();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final pcs = ref.watch(pcsProvider);
    if (!pcs.loaded) return const Scaffold(body: Center(child: CircularProgressIndicator()));
    return pcs.active == null ? const PairScreen() : const HomeScreen();
  }
}
