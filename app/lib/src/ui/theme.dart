import 'package:material_ui/material_ui.dart';

/// Food's colours carried over (docs/PLAN.md, "Decisions"): deep green and copper.
const friskGreen = Color(0xFF1D5B42);
const friskCopper = Color(0xFFC27A3D);

ThemeData friskTheme(Brightness brightness) {
  return ThemeData(
    colorScheme: ColorScheme.fromSeed(
      seedColor: friskGreen,
      brightness: brightness,
      primary: brightness == Brightness.light ? friskGreen : null,
      tertiary: friskCopper,
    ),
  );
}
