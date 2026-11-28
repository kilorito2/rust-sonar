import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/discovery.dart';
import '../../core/pairing.dart';
import '../../l10n/app_localizations.dart';
import '../../state/providers.dart';
import '../theme.dart';
import 'scan_screen.dart';

String pairErrorText(L l, PairError e) => switch (e) {
      PairError.notRustSonar => l.errNotRustSonar,
      PairError.unsupportedVersion => l.errVersion,
      PairError.badHost => l.errHost,
      PairError.badPort => l.errPort,
      PairError.badToken => l.errToken,
    };

/// Emparejar: PCs guardadas, PCs encontradas en la red (mDNS), escanear QR o entrada manual.
class PairScreen extends ConsumerStatefulWidget {
  const PairScreen({super.key});

  @override
  ConsumerState<PairScreen> createState() => _PairScreenState();
}

class _PairScreenState extends ConsumerState<PairScreen> {
  final _discovery = PcDiscovery();
  List<DiscoveredPc> _found = const [];
  bool _searching = true;

  @override
  void initState() {
    super.initState();
    unawaited(_startDiscovery());
  }

  Future<void> _startDiscovery() async {
    try {
      await _discovery.start((pcs) {
        if (mounted) setState(() => _found = pcs);
      });
    } catch (_) {
      // Sin mDNS (permiso, red): quedan el QR y la entrada manual.
    }
    // Pasado un rato se deja de mostrar «buscando…» aunque siga escuchando.
    await Future<void>.delayed(const Duration(seconds: 6));
    if (mounted) setState(() => _searching = false);
  }

  @override
  void dispose() {
    unawaited(_discovery.stop());
    super.dispose();
  }

  Future<void> _use(PcLink link) async {
    await ref.read(pcsProvider.notifier).add(link);
    if (mounted && Navigator.of(context).canPop()) Navigator.of(context).pop();
  }

  Future<void> _scan() async {
    final link = await Navigator.of(context).push<PcLink>(MaterialPageRoute(builder: (_) => const ScanScreen()));
    if (link != null) await _use(link);
  }

  Future<void> _manual({DiscoveredPc? from}) async {
    final link = await showModalBottomSheet<PcLink>(
      context: context,
      isScrollControlled: true,
      backgroundColor: SonarColors.surface,
      builder: (_) => _ManualSheet(prefill: from),
    );
    if (link != null) await _use(link);
  }

  @override
  Widget build(BuildContext context) {
    final l = L.of(context);
    final pcs = ref.watch(pcsProvider);
    final saved = pcs.pcs;
    final savedIds = {for (final p in saved) p.id};
    final fresh = _found.where((f) => !savedIds.contains(f.id)).toList();

    return Scaffold(
      appBar: AppBar(title: Text(l.pairTitle)),
      body: ListView(padding: const EdgeInsets.all(16), children: [
        Text(l.pairSubtitle, style: const TextStyle(color: SonarColors.text2)),
        const SizedBox(height: 16),
        FilledButton.icon(
          onPressed: _scan,
          icon: const Icon(Icons.qr_code_scanner_rounded),
          label: Text(l.scanQr),
          style: FilledButton.styleFrom(minimumSize: const Size.fromHeight(52)),
        ),
        const SizedBox(height: 8),
        OutlinedButton.icon(
          onPressed: _manual,
          icon: const Icon(Icons.keyboard_rounded),
          label: Text(l.manualEntry),
          style: OutlinedButton.styleFrom(minimumSize: const Size.fromHeight(48)),
        ),
        if (saved.isNotEmpty) ...[
          const SizedBox(height: 24),
          Text(l.savedPcs, style: const TextStyle(fontWeight: FontWeight.w600)),
          const SizedBox(height: 8),
          for (final p in saved)
            Card(
              child: ListTile(
                leading: const Icon(Icons.computer_rounded, color: SonarColors.accent),
                title: Text(p.name),
                subtitle: Text('${p.host}:${p.port}'),
                trailing: p.id == pcs.activeId ? const Icon(Icons.check_circle_rounded, color: SonarColors.ok) : null,
                onTap: () async {
                  await ref.read(pcsProvider.notifier).select(p.id);
                  if (context.mounted && Navigator.of(context).canPop()) Navigator.of(context).pop();
                },
              ),
            ),
        ],
        const SizedBox(height: 24),
        Row(children: [
          Text(l.foundOnNetwork, style: const TextStyle(fontWeight: FontWeight.w600)),
          const SizedBox(width: 8),
          if (_searching) const SizedBox.square(dimension: 14, child: CircularProgressIndicator(strokeWidth: 2)),
        ]),
        const SizedBox(height: 8),
        if (fresh.isEmpty)
          Text(_searching ? l.searching : l.noneFound, style: const TextStyle(color: SonarColors.text3))
        else
          for (final f in fresh)
            Card(
              child: ListTile(
                leading: const Icon(Icons.wifi_rounded, color: SonarColors.accent),
                title: Text(f.name),
                subtitle: Text('${f.host}:${f.port} · ${l.needsToken}'),
                trailing: const Icon(Icons.chevron_right_rounded),
                onTap: () => _manual(from: f),
              ),
            ),
      ]),
    );
  }
}

class _ManualSheet extends StatefulWidget {
  const _ManualSheet({this.prefill});
  final DiscoveredPc? prefill;

  @override
  State<_ManualSheet> createState() => _ManualSheetState();
}

class _ManualSheetState extends State<_ManualSheet> {
  late final _host = TextEditingController(text: widget.prefill?.host ?? '');
  late final _port = TextEditingController(text: '${widget.prefill?.port ?? 7879}');
  final _token = TextEditingController();
  String? _error;

  @override
  void dispose() {
    _host.dispose();
    _port.dispose();
    _token.dispose();
    super.dispose();
  }

  void _submit() {
    final r = buildLink(host: _host.text, port: _port.text, token: _token.text, name: widget.prefill?.name);
    if (r.isOk) {
      Navigator.of(context).pop(r.link);
    } else {
      setState(() => _error = pairErrorText(L.of(context), r.error!));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = L.of(context);
    return Padding(
      padding: EdgeInsets.fromLTRB(16, 16, 16, 16 + MediaQuery.viewInsetsOf(context).bottom),
      child: Column(mainAxisSize: MainAxisSize.min, crossAxisAlignment: CrossAxisAlignment.stretch, children: [
        Text(widget.prefill?.name ?? l.manualEntry, style: const TextStyle(fontSize: 18, fontWeight: FontWeight.w600)),
        const SizedBox(height: 16),
        TextField(controller: _host, decoration: InputDecoration(labelText: l.host, hintText: '192.168.1.10'), keyboardType: TextInputType.url),
        const SizedBox(height: 10),
        TextField(controller: _port, decoration: InputDecoration(labelText: l.port), keyboardType: TextInputType.number),
        const SizedBox(height: 10),
        TextField(controller: _token, decoration: InputDecoration(labelText: l.token, helperText: l.tokenHelp), autocorrect: false, enableSuggestions: false),
        if (_error != null) Padding(padding: const EdgeInsets.only(top: 10), child: Text(_error!, style: const TextStyle(color: SonarColors.danger))),
        const SizedBox(height: 16),
        FilledButton(onPressed: _submit, style: FilledButton.styleFrom(minimumSize: const Size.fromHeight(48)), child: Text(l.connect)),
      ]),
    );
  }
}
