import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/src/rust/third_party/frisk_core/app/view.dart';
import 'package:frisk/src/ui/nutrition_table.dart';
import 'package:frisk/src/ui/widgets.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

/// What needs no Rust; the screens are tested against the real core in
/// integration_test/.
Widget host(Widget child) => MaterialApp(
  theme: friskTheme(Brightness.light),
  localizationsDelegates: [
    L10n.delegate,
    ...GlobalMaterialLocalizations.delegates,
  ],
  locale: const Locale('sv'),
  supportedLocales: L10n.supportedLocales,
  home: Scaffold(body: child),
);

void main() {
  setUpAll(() async {
    await initializeDateFormatting();
    Intl.defaultLocale = 'sv';
  });

  testWidgets('says what the core refused in Swedish', (tester) async {
    late L10n l;
    await tester.pumpWidget(
      host(
        Builder(
          builder: (context) {
            l = context.l10n;
            return const SizedBox();
          },
        ),
      ),
    );
    String said(String e) => problem(l, Exception(e));
    expect(said('bad data: servings'), l.errServings);
    expect(said('AnyhowException(bad data: no_weight)'), l.errNoWeight);
    expect(said('bad data: not a Frisk file: invalid Zip'), l.errFile);
    expect(said('database: locked'), l.errorGeneric);
    expect(dayName(l, today()), l.today);
    expect(
      dayName(l, dayText(DateTime.now().subtract(const Duration(days: 1)))),
      l.yesterday,
    );
    expect(dayName(l, '2026-02-03'), 'Tis 3 feb.');
    expect(longDay(l, '2026-02-03'), 'tisdag 3 februari');
    expect(longDay(l, today()), l.today);
    expect(numText(2.5), '2,5');
    expect(numText(80), '80');
  });

  testWidgets('a loader shows the latest answer, not the slowest', (
    tester,
  ) async {
    Widget page(String q, Duration wait) => host(
      Loader<String>(
        watch: q,
        load: () => Future.delayed(wait, () => q),
        builder: (_, v) => Text(v),
      ),
    );
    await tester.pumpWidget(page('gammal', const Duration(seconds: 2)));
    await tester.pumpWidget(page('ny', const Duration(milliseconds: 100)));
    await tester.pump(const Duration(seconds: 3));
    expect(find.text('ny'), findsOneWidget);
  });

  testWidgets('a keyboard on its way out never has less than no height', (
    tester,
  ) async {
    late double height;
    await tester.pumpWidget(
      MediaQuery(
        data: const MediaQueryData(viewInsets: EdgeInsets.only(bottom: -30)),
        child: Builder(
          builder: (context) {
            height = keyboardOf(context);
            return const SizedBox();
          },
        ),
      ),
    );
    expect(height, 0);
  });

  testWidgets('a nutrition table lists its rows', (tester) async {
    await tester.pumpWidget(
      host(
        const NutritionTable(
          NutritionView(
            kcal: 104,
            split: EnergyShares(protein: 10, fat: 90, carbs: 0, alcohol: 0),
            main: [
              NutrientRow(
                key: 'fat',
                name: 'Fett',
                amount: '10 g',
                ri: '',
                sub: false,
              ),
              NutrientRow(
                key: 'satfat',
                name: 'varav mättat fett',
                amount: '3 g',
                ri: '',
                sub: true,
              ),
            ],
            more: [],
            micro: [],
            grade: 'good',
            treat: false,
            richIn: ['protein'],
            much: [],
          ),
          per: 'per 100 g',
        ),
      ),
    );
    expect(find.text('varav mättat fett'), findsOneWidget);
    expect(find.text('10 g'), findsOneWidget);
    expect(find.text('Fett 90 %'), findsOneWidget);
    expect(find.text('Näringsrik'), findsOneWidget);
  });
}
