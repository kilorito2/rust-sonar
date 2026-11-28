import 'dart:io';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:rust_sonar_remote/l10n/app_localizations.dart';
import 'package:rust_sonar_remote/ui/localization.dart';
import 'package:rust_sonar_remote/ui/theme.dart';

/// Carga Inter de verdad (por defecto los tests usan una fuente de cuadrados, más ancha).
Future<void> loadInter() async {
  final loader = FontLoader('Inter');
  for (final f in ['Inter-Regular.ttf', 'Inter-Medium.ttf', 'Inter-SemiBold.ttf']) {
    final bytes = File('assets/fonts/$f').readAsBytesSync();
    loader.addFont(Future.value(ByteData.view(bytes.buffer)));
  }
  await loader.load();
}

int lineCount(WidgetTester tester, Finder text) {
  final rp = tester.renderObject<RenderParagraph>(text);
  final tp = TextPainter(text: rp.text, textDirection: TextDirection.ltr, textScaler: rp.textScaler)
    ..layout(maxWidth: rp.constraints.maxWidth);
  final lines = tp.computeLineMetrics().length;
  tp.dispose();
  return lines;
}

void main() {
  setUpAll(loadInter);

  // Escala 1,3: «Tamaño de fuente» del sistema agrandado (muy común en Samsung), que es como se
  // partía «Mezclador» en dos líneas.
  for (final locale in const [Locale('es'), Locale('en')]) {
    for (final scale in const [1.0, 1.3]) {
    testWidgets('las etiquetas de la barra inferior entran en una línea (${locale.languageCode}, 360 dp, texto ×$scale)', (tester) async {
      tester.view.physicalSize = const Size(360, 780);
      tester.view.devicePixelRatio = 1;
      tester.platformDispatcher.textScaleFactorTestValue = scale;
      addTearDown(tester.view.reset);
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);

      late L l;
      await tester.pumpWidget(MaterialApp(
        theme: sonarTheme(),
        locale: locale,
        localizationsDelegates: appLocalizationsDelegates,
        supportedLocales: L.supportedLocales,
        home: Builder(builder: (context) {
          l = L.of(context);
          return Scaffold(
            bottomNavigationBar: NavigationBar(
              selectedIndex: 0,
              destinations: [
                NavigationDestination(icon: const Icon(Icons.tune_rounded), label: l.navMixer),
                NavigationDestination(icon: const Icon(Icons.mic_rounded), label: l.navMic),
                NavigationDestination(icon: const Icon(Icons.equalizer_rounded), label: l.navEq),
                NavigationDestination(icon: const Icon(Icons.podcasts_rounded), label: l.navStreamer),
                NavigationDestination(icon: const Icon(Icons.apps_rounded), label: l.navApps),
              ],
            ),
          );
        }),
      ));
      await tester.pumpAndSettle();

      for (final label in [l.navMixer, l.navMic, l.navEq, l.navStreamer, l.navApps]) {
        expect(lineCount(tester, find.text(label)), 1, reason: '«$label» se parte en dos líneas');
      }
    });
    }
  }
}
