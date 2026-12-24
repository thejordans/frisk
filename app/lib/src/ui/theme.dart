import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import 'icons.dart';

export 'icons.dart';

/// Food's colours, as they are in its app.css: white, a calm deep green, and copper only
/// as small details.
@immutable
class FriskColors extends ThemeExtension<FriskColors> {
  const FriskColors({
    required this.soft,
    required this.surface,
    required this.line,
    required this.muted,
    required this.band,
    required this.bandInk,
    required this.copper,
    required this.starEmpty,
    required this.danger,
    required this.protein,
    required this.fat,
    required this.carbs,
    required this.alcohol,
  });

  /// Panels on the page.
  final Color soft;

  /// Buttons, fields and cards, also on a panel.
  final Color surface;
  final Color line;
  final Color muted;

  /// The full-width band among the recipes.
  final Color band, bandInk;

  /// Stars, and what is over a goal.
  final Color copper;
  final Color starEmpty;
  final Color danger;

  /// The parts of the energy: told apart also by the colour-blind.
  final Color protein, fat, carbs, alcohol;

  static const light = FriskColors(
    soft: Color(0xFFF4F5F1),
    surface: Color(0xFFFFFFFF),
    line: Color(0xFFE3E6E1),
    muted: Color(0xFF5D6762),
    band: Color(0xFF173F30),
    bandInk: Color(0xFFF3F1EA),
    copper: Color(0xFFC27A3D),
    starEmpty: Color(0xFFD9D6CF),
    danger: Color(0xFFB3261E),
    protein: Color(0xFF2A78D6),
    fat: Color(0xFFEB6834),
    carbs: Color(0xFF1BAF7A),
    alcohol: Color(0xFF7C7F88),
  );
  static const dark = FriskColors(
    soft: Color(0xFF141C19),
    surface: Color(0xFF18211D),
    line: Color(0xFF26302C),
    muted: Color(0xFF9CA8A2),
    band: Color(0xFF1B3A2E),
    bandInk: Color(0xFFEEF2EF),
    copper: Color(0xFFE2A676),
    starEmpty: Color(0xFF3A4540),
    danger: Color(0xFFF2B8B5),
    protein: Color(0xFF3987E5),
    fat: Color(0xFFD95926),
    carbs: Color(0xFF199E70),
    alcohol: Color(0xFF8F929B),
  );

  /// The colours of plants, counted in Balans.
  static const plants = {
    'red': Color(0xFFD83A34),
    'orange': Color(0xFFF0A020),
    'green': Color(0xFF3FA34D),
    'purple': Color(0xFF7B3FA0),
    'white': Color(0xFFF1EBDD),
  };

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

  /// 13, muted.
  TextStyle get small => text.bodySmall!;

  /// As the text around it, muted.
  TextStyle get muted => text.bodyMedium!.copyWith(color: frisk.muted);

  /// Digits of one width, so amounts stand still when they change and line up in a column.
  TextStyle even(TextStyle style) =>
      style.copyWith(fontFeatures: const [FontFeature.tabularFigures()]);

  /// Phones and narrow windows: the menu is a drawer, buttons float.
  bool get narrow => MediaQuery.sizeOf(this).width <= 900;
}

/// Light, dark or as the device, chosen on this device.
class Look {
  Look._();
  static final mode = ValueNotifier(ThemeMode.system);

  static Future<void> read() async =>
      mode.value = switch (await core.choice(key: 'theme')) {
        'light' => ThemeMode.light,
        'dark' => ThemeMode.dark,
        _ => ThemeMode.system,
      };

  static IconData get icon => switch (mode.value) {
    ThemeMode.system => Ic.auto,
    ThemeMode.light => Ic.light,
    ThemeMode.dark => Ic.dark,
  };

  /// As the device, light, dark, and around.
  static Future<void> next() async {
    mode.value = switch (mode.value) {
      ThemeMode.system => ThemeMode.light,
      ThemeMode.light => ThemeMode.dark,
      ThemeMode.dark => ThemeMode.system,
    };
    await core.setChoice(
      key: 'theme',
      value: mode.value == ThemeMode.system ? null : mode.value.name,
    );
  }
}

const radius = BorderRadius.all(Radius.circular(12));

ThemeData friskTheme(Brightness brightness) {
  final light = brightness == Brightness.light;
  final c = light ? FriskColors.light : FriskColors.dark;
  final ink = light ? const Color(0xFF1B2420) : const Color(0xFFE8ECE9);
  final page = light ? Colors.white : const Color(0xFF0F1513);
  final primary = light ? const Color(0xFF1D5B42) : const Color(0xFF74C69D);
  final onPrimary = light ? Colors.white : const Color(0xFF0C1411);
  final primarySoft = light ? const Color(0xFFE5EFE9) : const Color(0xFF1D2E27);
  final scheme =
      ColorScheme.fromSeed(
        seedColor: const Color(0xFF1D5B42),
        brightness: brightness,
      ).copyWith(
        primary: primary,
        onPrimary: onPrimary,
        primaryContainer: primarySoft,
        onPrimaryContainer: primary,
        secondaryContainer: primarySoft,
        onSecondaryContainer: primary,
        surface: page,
        onSurface: ink,
        onSurfaceVariant: c.muted,
        outline: c.muted,
        outlineVariant: c.line,
        error: c.danger,
        surfaceTint: Colors.transparent,
      );
  TextStyle t(
    double size,
    FontWeight weight, [
    double height = 1.45,
    double spacing = 0,
  ]) => TextStyle(
    fontFamily: 'Figtree',
    fontSize: size,
    fontWeight: weight,
    height: height,
    letterSpacing: spacing,
    color: ink,
  );
  final text = TextTheme(
    // the name of a page; on a wide screen `PageTitle` makes it larger
    headlineLarge: t(30, FontWeight.w800, 1.15, -0.3),
    headlineMedium: t(28, FontWeight.w800, 1.15, -0.3),
    headlineSmall: t(24, FontWeight.w800, 1.15, -0.2),
    titleLarge: t(22, FontWeight.w800, 1.2, -0.2),
    titleMedium: t(18, FontWeight.w800, 1.25, -0.1),
    titleSmall: t(15, FontWeight.w700, 1.25),
    bodyLarge: t(17, FontWeight.w400, 1.5),
    bodyMedium: t(16, FontWeight.w400),
    bodySmall: t(13, FontWeight.w400, 1.45).copyWith(color: c.muted),
    labelLarge: t(15, FontWeight.w700, 1.3),
    labelMedium: t(14, FontWeight.w600, 1.3),
    labelSmall: t(12, FontWeight.w700, 1.3, 0.7),
  );
  final base = ThemeData(
    colorScheme: scheme,
    fontFamily: 'Figtree',
    textTheme: text,
    scaffoldBackgroundColor: page,
    canvasColor: c.surface,
    extensions: [c],
    // the same size with a finger as with a mouse; what is to be hit is made large
    materialTapTargetSize: MaterialTapTargetSize.shrinkWrap,
    visualDensity: VisualDensity.standard,
    splashFactory: InkSparkle.splashFactory,
    iconTheme: IconThemeData(size: 20, color: ink),
  );
  const pill = StadiumBorder();
  final line = BorderSide(color: c.line, width: 1.5);
  final chosen = WidgetStateColor.resolveWith(
    (s) => s.contains(WidgetState.selected) ? primarySoft : c.surface,
  );
  OutlineInputBorder box(Color color) => OutlineInputBorder(
    borderRadius: const BorderRadius.all(Radius.circular(10)),
    borderSide: BorderSide(color: color, width: 1.5),
  );
  final button = ButtonStyle(
    textStyle: WidgetStatePropertyAll(text.labelLarge),
    padding: const WidgetStatePropertyAll(
      EdgeInsets.symmetric(horizontal: 18, vertical: 10),
    ),
    minimumSize: const WidgetStatePropertyAll(Size(0, 44)),
    shape: const WidgetStatePropertyAll(pill),
    iconSize: const WidgetStatePropertyAll(18),
    elevation: const WidgetStatePropertyAll(0),
  );
  Color? off(Set<WidgetState> s, Color color) =>
      s.contains(WidgetState.disabled) ? color.withValues(alpha: 0.5) : color;
  return base.copyWith(
    appBarTheme: AppBarTheme(
      backgroundColor: page,
      foregroundColor: ink,
      elevation: 0,
      scrolledUnderElevation: 0,
      titleTextStyle: text.titleLarge,
    ),
    dividerTheme: DividerThemeData(color: c.line, space: 1, thickness: 1),
    inputDecorationTheme: InputDecorationThemeData(
      filled: true,
      fillColor: c.surface,
      isDense: true,
      contentPadding: const EdgeInsets.symmetric(horizontal: 12, vertical: 13),
      hintStyle: text.bodyMedium!.copyWith(color: c.muted),
      labelStyle: text.bodyMedium!.copyWith(color: c.muted),
      helperStyle: text.bodySmall,
      border: box(c.line),
      enabledBorder: box(c.line),
      disabledBorder: box(c.line),
      focusedBorder: box(primary),
      errorBorder: box(c.danger),
      focusedErrorBorder: box(c.danger),
    ),
    filledButtonTheme: FilledButtonThemeData(
      style: button.copyWith(
        backgroundColor: WidgetStateProperty.resolveWith(
          (s) => off(s, primary),
        ),
        foregroundColor: WidgetStatePropertyAll(onPrimary),
        iconColor: WidgetStatePropertyAll(onPrimary),
      ),
    ),
    outlinedButtonTheme: OutlinedButtonThemeData(
      style: button.copyWith(
        backgroundColor: WidgetStatePropertyAll(c.surface),
        foregroundColor: WidgetStateProperty.resolveWith((s) => off(s, ink)),
        iconColor: WidgetStateProperty.resolveWith((s) => off(s, ink)),
        side: WidgetStatePropertyAll(line),
      ),
    ),
    textButtonTheme: TextButtonThemeData(
      style: button.copyWith(
        textStyle: WidgetStatePropertyAll(
          text.bodyMedium!.copyWith(fontWeight: FontWeight.w600),
        ),
        foregroundColor: WidgetStateProperty.resolveWith(
          (s) => off(s, primary),
        ),
        padding: const WidgetStatePropertyAll(
          EdgeInsets.symmetric(horizontal: 10, vertical: 6),
        ),
        minimumSize: const WidgetStatePropertyAll(Size(0, 40)),
      ),
    ),
    iconButtonTheme: IconButtonThemeData(
      style: ButtonStyle(
        minimumSize: const WidgetStatePropertyAll(Size.square(44)),
        padding: const WidgetStatePropertyAll(EdgeInsets.all(8)),
        iconSize: const WidgetStatePropertyAll(20),
        foregroundColor: WidgetStateProperty.resolveWith(
          (s) => s.contains(WidgetState.disabled)
              ? ink.withValues(alpha: 0.4)
              : ink,
        ),
      ),
    ),
    chipTheme: ChipThemeData(
      color: chosen,
      side: WidgetStateBorderSide.resolveWith(
        (s) => BorderSide(
          color: s.contains(WidgetState.selected) ? primary : c.line,
          width: 1.5,
        ),
      ),
      shape: pill,
      showCheckmark: false,
      labelStyle: text.labelMedium!.copyWith(
        color: WidgetStateColor.resolveWith(
          (s) => s.contains(WidgetState.selected) ? primary : ink,
        ),
      ),
      labelPadding: const EdgeInsets.symmetric(horizontal: 5),
      padding: const EdgeInsets.symmetric(horizontal: 9, vertical: 10),
      iconTheme: IconThemeData(size: 16, color: primary),
      deleteIconColor: c.muted,
    ),
    checkboxTheme: CheckboxThemeData(
      side: BorderSide(color: c.muted, width: 2),
      fillColor: WidgetStateProperty.resolveWith(
        (s) => s.contains(WidgetState.selected) ? primary : Colors.transparent,
      ),
      checkColor: WidgetStatePropertyAll(onPrimary),
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.all(Radius.circular(5)),
      ),
    ),
    listTileTheme: ListTileThemeData(
      titleTextStyle: text.bodyMedium!.copyWith(fontWeight: FontWeight.w600),
      subtitleTextStyle: text.bodySmall,
      iconColor: primary,
      minVerticalPadding: 8,
      minTileHeight: 48,
      horizontalTitleGap: 12,
    ),
    popupMenuTheme: PopupMenuThemeData(
      color: c.surface,
      elevation: 8,
      textStyle: text.bodyMedium,
      shape: RoundedRectangleBorder(
        borderRadius: radius,
        side: BorderSide(color: c.line),
      ),
    ),
    dialogTheme: DialogThemeData(
      backgroundColor: c.surface,
      titleTextStyle: text.titleLarge,
      contentTextStyle: text.bodyMedium,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.all(Radius.circular(18)),
      ),
    ),
    snackBarTheme: SnackBarThemeData(
      behavior: SnackBarBehavior.floating,
      backgroundColor: light ? ink : c.bandInk,
      contentTextStyle: text.bodyMedium!.copyWith(color: page),
      actionTextColor: light
          ? const Color(0xFF74C69D)
          : const Color(0xFF1D5B42),
      insetPadding: const EdgeInsets.fromLTRB(16, 5, 16, 84),
      shape: const RoundedRectangleBorder(borderRadius: radius),
    ),
    bottomSheetTheme: BottomSheetThemeData(
      backgroundColor: c.surface,
      modalBarrierColor: const Color(0x990B110E),
      dragHandleColor: c.line,
      shape: const RoundedRectangleBorder(
        borderRadius: BorderRadius.vertical(top: Radius.circular(18)),
      ),
      constraints: const BoxConstraints(maxWidth: 640),
    ),
    drawerTheme: DrawerThemeData(
      backgroundColor: page,
      scrimColor: const Color(0x880B110E),
      shape: Border(right: BorderSide(color: c.line)),
    ),
    switchTheme: SwitchThemeData(
      trackOutlineColor: WidgetStatePropertyAll(c.line),
    ),
  );
}
