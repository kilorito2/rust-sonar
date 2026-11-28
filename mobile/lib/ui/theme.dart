import 'package:material_ui/material_ui.dart';

/// Paleta de Rust Sonar (la misma que src/ui/theme.rs en escritorio).
abstract final class SonarColors {
  static const bg = Color(0xFF0D0F13);
  static const sidebar = Color(0xFF111419);
  static const surface = Color(0xFF161A21);
  static const surface2 = Color(0xFF1C212A);
  static const surface3 = Color(0xFF252B36);
  static const border = Color(0xFF242A34);
  static const borderStrong = Color(0xFF343C4A);
  static const text = Color(0xFFE6E9EF);
  static const text2 = Color(0xFF9AA3B2);
  static const text3 = Color(0xFF677080);
  static const accent = Color(0xFF2DD4BF);
  static const danger = Color(0xFFF87171);
  static const warn = Color(0xFFFBBF24);
  static const ok = Color(0xFF4ADE80);
  static const master = Color(0xFFE5E7EB);
  static const mic = Color(0xFFF472B6);
  static const stream = Color(0xFFFB7A3C);

  static Color channel(String id) => switch (id) {
        'game' => const Color(0xFF84CC16),
        'chat' => const Color(0xFF38BDF8),
        'media' => const Color(0xFFFBBF24),
        'aux' => const Color(0xFFA78BFA),
        'mic' => mic,
        'master' => master,
        'stream' => stream,
        _ => accent,
      };
}

IconData channelIcon(String id) => switch (id) {
      'game' => Icons.sports_esports_rounded,
      'chat' => Icons.forum_rounded,
      'media' => Icons.music_note_rounded,
      'aux' => Icons.grid_view_rounded,
      'mic' => Icons.mic_rounded,
      'master' => Icons.headphones_rounded,
      _ => Icons.graphic_eq_rounded,
    };

ThemeData sonarTheme() {
  const scheme = ColorScheme.dark(
    primary: SonarColors.accent,
    onPrimary: SonarColors.bg,
    secondary: SonarColors.accent,
    surface: SonarColors.surface,
    onSurface: SonarColors.text,
    error: SonarColors.danger,
    outline: SonarColors.border,
  );
  final base = ThemeData(useMaterial3: true, colorScheme: scheme, fontFamily: 'Inter', brightness: Brightness.dark);
  return base.copyWith(
    scaffoldBackgroundColor: SonarColors.bg,
    appBarTheme: const AppBarTheme(backgroundColor: SonarColors.bg, foregroundColor: SonarColors.text, elevation: 0, centerTitle: false),
    cardTheme: const CardThemeData(
      color: SonarColors.surface,
      elevation: 0,
      margin: EdgeInsets.zero,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.all(Radius.circular(14)), side: BorderSide(color: SonarColors.border)),
    ),
    navigationBarTheme: NavigationBarThemeData(
      backgroundColor: SonarColors.sidebar,
      indicatorColor: SonarColors.accent.withValues(alpha: 0.18),
      // Etiquetas cortas y en una sola línea (con 5 pestañas cada una tiene ~70 dp de ancho).
      labelTextStyle: WidgetStatePropertyAll(base.textTheme.labelSmall?.copyWith(fontWeight: FontWeight.w500, fontSize: 11.5, letterSpacing: 0)),
    ),
    dividerTheme: const DividerThemeData(color: SonarColors.border, space: 1),
    inputDecorationTheme: const InputDecorationTheme(
      filled: true,
      fillColor: SonarColors.surface2,
      border: OutlineInputBorder(borderRadius: BorderRadius.all(Radius.circular(10)), borderSide: BorderSide(color: SonarColors.border)),
    ),
    snackBarTheme: const SnackBarThemeData(backgroundColor: SonarColors.surface3, contentTextStyle: TextStyle(color: SonarColors.text)),
  );
}
