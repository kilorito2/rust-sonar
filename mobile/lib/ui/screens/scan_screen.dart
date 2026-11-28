import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import '../../core/pairing.dart';
import '../../l10n/app_localizations.dart';
import '../theme.dart';
import 'pair_screen.dart' show pairErrorText;

/// Escanea el QR de Ajustes → Control remoto. Devuelve el [PcLink] con `Navigator.pop`.
class ScanScreen extends StatefulWidget {
  const ScanScreen({super.key});

  @override
  State<ScanScreen> createState() => _ScanScreenState();
}

class _ScanScreenState extends State<ScanScreen> {
  final _controller = MobileScannerController(formats: const [BarcodeFormat.qrCode]);
  bool _done = false;
  String? _lastError;

  void _onDetect(BarcodeCapture capture) {
    if (_done) return;
    for (final b in capture.barcodes) {
      final raw = b.rawValue;
      if (raw == null) continue;
      final r = parsePairUri(raw);
      if (r.isOk) {
        _done = true;
        Navigator.of(context).pop(r.link);
        return;
      }
      final msg = pairErrorText(L.of(context), r.error!);
      if (msg != _lastError) setState(() => _lastError = msg);
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = L.of(context);
    return Scaffold(
      appBar: AppBar(title: Text(l.scanTitle)),
      body: Stack(fit: StackFit.expand, children: [
        MobileScanner(
          controller: _controller,
          onDetect: _onDetect,
          errorBuilder: (context, error) => Center(
            child: Padding(padding: const EdgeInsets.all(24), child: Text(l.cameraError, textAlign: TextAlign.center)),
          ),
        ),
        // Marco guía.
        Center(
          child: Container(
            width: 240,
            height: 240,
            decoration: BoxDecoration(border: Border.all(color: SonarColors.accent, width: 3), borderRadius: BorderRadius.circular(18)),
          ),
        ),
        Positioned(
          left: 16,
          right: 16,
          bottom: 32,
          child: Card(
            color: SonarColors.surface.withValues(alpha: 0.92),
            child: Padding(
              padding: const EdgeInsets.all(14),
              child: Text(_lastError ?? l.scanHint, textAlign: TextAlign.center, style: TextStyle(color: _lastError == null ? SonarColors.text : SonarColors.warn)),
            ),
          ),
        ),
      ]),
    );
  }
}
