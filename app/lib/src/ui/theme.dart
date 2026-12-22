import 'package:material_ui/material_ui.dart';

/// Food's colours carried over (docs/PLAN.md, "Decisions"): white, a calm deep
/// green, and copper only as small details. The seed gives the shades Food never
/// needed; the ones it had are set as they were.
@immutable
class FriskColors extends ThemeExtension<FriskColors> {
  const FriskColors({
    required this.soft,
    required this.line,
    required this.muted,
    required this.copper,
    required this.carbs,
  });

  /// Panels and fields on the page.
  final Color soft;
  final Color line;
  final Color muted;

  /// Stars, what is over a goal, and fat.
  final Color copper;
  final Color carbs;

  static const light = FriskColors(
    soft: Color(0xFFF4F5F1),
    line: Color(0xFFE3E6E1),
    muted: Color(0xFF5D6762),
    copper: Color(0xFFC27A3D),
    carbs: Color(0xFF7FA58F),
  );
  static const dark = FriskColors(
    soft: Color(0xFF18211D),
    line: Color(0xFF26302C),
    muted: Color(0xFF9CA8A2),
    copper: Color(0xFFE2A676),
    carbs: Color(0xFF4F7F68),
  );

  @override
  FriskColors copyWith() => this;

  @override
  FriskColors lerp(FriskColors? other, double t) =>
      other == null || t < 0.5 ? this : other;
}

extension FriskTheme on BuildContext {
  FriskColors get frisk => Theme.of(this).extension<FriskColors>()!;
  ColorScheme get colors => Theme.of(this).colorScheme;
  TextTheme get text => Theme.of(this).textTheme;
  TextStyle get small => text.bodySmall!.copyWith(color: frisk.muted);
}

ThemeData friskTheme(Brightness brightness) {
  final light = brightness == Brightness.light;
  final c = light ? FriskColors.light : FriskColors.dark;
  final ink = light ? const Color(0xFF1B2420) : const Color(0xFFE8ECE9);
  final page = light ? Colors.white : const Color(0xFF0F1513);
  final scheme =
      ColorScheme.fromSeed(
        seedColor: const Color(0xFF1D5B42),
        brightness: brightness,
      ).copyWith(
        primary: light ? const Color(0xFF1D5B42) : const Color(0xFF74C69D),
        onPrimary: light ? Colors.white : const Color(0xFF0C1411),
        primaryContainer: light
            ? const Color(0xFFE5EFE9)
            : const Color(0xFF1D2E27),
        onPrimaryContainer: light ? const Color(0xFF1D5B42) : ink,
        secondaryContainer: light
            ? const Color(0xFFE5EFE9)
            : const Color(0xFF1D2E27),
        onSecondaryContainer: ink,
        surface: page,
        onSurface: ink,
        onSurfaceVariant: c.muted,
        outlineVariant: c.line,
        surfaceTint: Colors.transparent,
      );
  final base = ThemeData(
    colorScheme: scheme,
    fontFamily: 'Figtree',
    scaffoldBackgroundColor: page,
    extensions: [c],
  );
  final t = base.textTheme;
  TextStyle heavy(TextStyle? s, double size) => s!.copyWith(
    fontSize: size,
    fontWeight: FontWeight.w800,
    height: 1.2,
    letterSpacing: -0.2,
  );
  final button = RoundedRectangleBorder(
    borderRadius: BorderRadius.circular(12),
  );
  return base.copyWith(
    textTheme: t.copyWith(
      headlineMedium: heavy(t.headlineMedium, 28),
      titleLarge: heavy(t.titleLarge, 21),
      titleMedium: heavy(t.titleMedium, 17),
    ),
    appBarTheme: AppBarTheme(
      backgroundColor: page,
      foregroundColor: ink,
      elevation: 0,
      scrolledUnderElevation: 0,
      titleTextStyle: heavy(t.titleLarge, 21).copyWith(color: ink),
    ),
    navigationBarTheme: NavigationBarThemeData(
      backgroundColor: page,
      indicatorColor: scheme.primaryContainer,
    ),
    navigationRailTheme: NavigationRailThemeData(
      backgroundColor: c.soft,
      indicatorColor: scheme.primaryContainer,
    ),
    dividerTheme: DividerThemeData(color: c.line, space: 1, thickness: 1),
    inputDecorationTheme: InputDecorationThemeData(
      filled: true,
      fillColor: c.soft,
      border: OutlineInputBorder(
        borderRadius: BorderRadius.circular(12),
        borderSide: BorderSide.none,
      ),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        minimumSize: const Size(0, 48),
        shape: button,
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: OutlinedButton.styleFrom(
        minimumSize: const Size(0, 48),
        shape: button,
        side: BorderSide(color: c.line),
      ),
    ),
    bottomSheetTheme: BottomSheetThemeData(
      backgroundColor: page,
      showDragHandle: true,
      constraints: const BoxConstraints(maxWidth: 560),
    ),
  );
}
