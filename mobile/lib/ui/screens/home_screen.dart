import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../widgets/common.dart';
import 'apps_screen.dart';
import 'eq_screen.dart';
import 'mic_screen.dart';
import 'mixer_screen.dart';
import 'pair_screen.dart';
import 'settings_screen.dart';
import 'streamer_screen.dart';

/// Pestañas: Mezclador, Mic, EQ, Streamer y Apps. Ajustes va arriba a la derecha.
class HomeScreen extends ConsumerStatefulWidget {
  const HomeScreen({super.key});

  @override
  ConsumerState<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends ConsumerState<HomeScreen> {
  static const _micTab = 1;
  int _tab = 0;
  late final AppLifecycleListener _lifecycle;

  @override
  void initState() {
    super.initState();
    // En segundo plano se suelta la conexión (batería y micro de la PC); al volver, se reabre.
    _lifecycle = AppLifecycleListener(
      onHide: () => ref.read(remoteProvider.notifier).pause(),
      onShow: () {
        final ctl = ref.read(remoteProvider.notifier);
        ctl.setMicMeters(_tab == _micTab);
        ctl.resume();
      },
    );
  }

  @override
  void dispose() {
    _lifecycle.dispose();
    super.dispose();
  }

  void _select(int i) {
    setState(() => _tab = i);
    // Los vúmetros del micro solo se piden con su pantalla a la vista: así el micro de la PC
    // vuelve a «a demanda» en cuanto se sale.
    ref.read(remoteProvider.notifier).setMicMeters(i == _micTab);
  }

  void _repair() => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const PairScreen()));

  @override
  Widget build(BuildContext context) {
    final l = L.of(context);
    listenForErrors(ref, context);
    final name = ref.watch(pcsProvider.select((s) => s.active?.name)) ?? '';
    final body = switch (_tab) {
      0 => const MixerScreen(),
      1 => const MicScreen(),
      2 => const EqScreen(),
      3 => const StreamerScreen(),
      _ => const AppsScreen(),
    };
    return Scaffold(
      appBar: AppBar(
        title: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          const Text('Rust Sonar', style: TextStyle(fontWeight: FontWeight.w600)),
          Text(name, style: Theme.of(context).textTheme.bodySmall),
        ]),
        actions: [
          IconButton(
            tooltip: l.settingsTitle,
            icon: const Icon(Icons.settings_rounded),
            onPressed: () => Navigator.of(context).push(MaterialPageRoute<void>(builder: (_) => const SettingsScreen())),
          ),
        ],
      ),
      body: SafeArea(
        child: Column(children: [
          ConnectionBanner(onRepair: _repair),
          Expanded(child: body),
        ]),
      ),
      bottomNavigationBar: NavigationBar(
        selectedIndex: _tab,
        onDestinationSelected: _select,
        destinations: [
          NavigationDestination(icon: const Icon(Icons.tune_rounded), label: l.navMixer),
          NavigationDestination(icon: const Icon(Icons.mic_rounded), label: l.navMic),
          NavigationDestination(icon: const Icon(Icons.equalizer_rounded), label: l.navEq),
          NavigationDestination(icon: const Icon(Icons.podcasts_rounded), label: l.navStreamer),
          NavigationDestination(icon: const Icon(Icons.apps_rounded), label: l.navApps),
        ],
      ),
    );
  }
}
