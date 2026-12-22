import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/main.dart';
import 'package:frisk/src/rust/api/about.dart';
import 'package:frisk/src/rust/api/app.dart' as core;
import 'package:frisk/src/rust/frb_generated.dart';
import 'package:integration_test/integration_test.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:material_ui/material_ui.dart';

/// Runs on a real device or desktop with the real Rust library and database:
/// `flutter test integration_test` (on Linux CI under xvfb).
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  late Directory dir;
  setUpAll(() async {
    await initializeDateFormatting('sv');
    await RustLib.init();
    dir = await Directory.systemTemp.createTemp('frisk-test');
    await core.openApp(dir: dir.path);
  });
  tearDownAll(() => dir.delete(recursive: true));

  Future<void> tapText(WidgetTester t, String text) async {
    await t.ensureVisible(find.text(text).last);
    await t.pumpAndSettle();
    await t.tap(find.text(text).last);
    await t.pumpAndSettle();
  }

  Future<void> back(WidgetTester t) async {
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
  }

  Finder field(String label) => find.widgetWithText(TextField, label);

  Future<void> section(WidgetTester t, IconData icon) async {
    await t.tap(find.byIcon(icon).first);
    await t.pumpAndSettle();
  }

  testWidgets('a day with the app: an ingredient, a recipe, the log, a list', (
    t,
  ) async {
    final reported = await about();
    expect(reported.sqliteVersion, startsWith('3.'));
    await t.pumpWidget(FriskApp(about: reported));
    await t.pumpAndSettle();
    expect(find.text('Idag'), findsOneWidget);

    // ---- an ingredient of one's own
    await section(t, Icons.eco_outlined);
    await tapText(t, 'Ny ingrediens');
    await t.enterText(field('Namn'), 'havregryn');
    await t.enterText(field('kcal'), '370');
    await t.enterText(field('1 dl väger (g)'), '35');
    await tapText(t, 'Spara');
    expect(find.text('Havregryn'), findsWidgets);
    await back(t);

    // ---- a recipe with it
    await section(t, Icons.menu_book_outlined);
    await tapText(t, 'Nytt recept');
    await t.enterText(field('Titel'), 'Gröt');
    await t.enterText(field('Antal'), '2');
    await t.enterText(field('Ingredienser'), '2 dl havregryn\n4 dl vatten');
    await t.enterText(field('Gör så här'), 'Koka {havregryn} i {vatten}.');
    await tapText(t, 'Spara');
    expect(find.textContaining('Koka 2 dl havregryn i 4 dl vatten.'), findsOne);
    await t.tap(find.byIcon(Icons.add_circle_outline).last);
    await t.pumpAndSettle();
    expect(find.textContaining('Koka 3 dl havregryn i 6 dl vatten.'), findsOne);

    // ---- logged from its page: 2 dl × 35 g × 3,7 kcal / 2 = 130 kcal
    await t.ensureVisible(find.text('Logga'));
    await tapText(t, 'Logga');
    expect(find.text('130 kcal'), findsWidgets);
    await t.tap(find.text('Lunch').last);
    await t.pumpAndSettle();
    await tapText(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal, 130);

    // ---- its ingredients on a new list
    await tapText(t, 'Handla');
    await t.enterText(field('Listans namn'), 'Veckan');
    await tapText(t, 'Spara');
    final lists = await core.lists();
    expect(
      (lists.single.name, lists.single.left),
      ('Veckan', 1),
    ); // not the water
    await back(t);

    // ---- the day shows it; taking it away can be undone
    await section(t, Icons.local_fire_department_outlined);
    expect(find.text('Gröt'), findsWidgets);
    await tapText(t, 'Gröt');
    await tapText(t, 'Ta bort');
    expect((await core.dayView(day: dayNow())).kcal, 0);
    await tapText(t, 'Ångra');
    expect((await core.dayView(day: dayNow())).kcal, 130);

    // ---- everything in one file, and back
    final file = '${dir.path}/kopia.frisk';
    await core.writeBackup(path: file);
    final r = await core.mergeBackup(path: file);
    expect(r.changes, 0); // all of it is here already
  });
}

String dayNow() => DateTime.now().toIso8601String().substring(0, 10);
