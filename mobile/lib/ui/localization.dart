import 'package:cupertino_ui/cupertino_ui.dart' show GlobalCupertinoLocalizations;
import 'package:flutter_localizations/flutter_localizations.dart' show GlobalWidgetsLocalizations;
import 'package:material_ui/material_ui.dart';

import '../l10n/app_localizations.dart';

/// Delegados de localización de la app. No usar `L.localizationsDelegates` (lo genera gen-l10n):
/// trae los de Material/Cupertino de flutter_localizations, que desde Flutter 3.47 ya no sirven
/// con `material_ui` y dejarían los widgets de Material sin textos en español.
const List<LocalizationsDelegate<Object>> appLocalizationsDelegates = [
  L.delegate,
  GlobalMaterialLocalizations.delegate,
  GlobalWidgetsLocalizations.delegate,
  GlobalCupertinoLocalizations.delegate,
];
