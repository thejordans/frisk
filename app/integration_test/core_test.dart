import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/main.dart';
import 'package:frisk/src/files/incoming.dart';
import 'package:frisk/src/photos/crop.dart';
import 'package:frisk/src/photos/pick.dart' as photos;
import 'package:frisk/src/language.dart';
import 'package:frisk/src/profile/copies.dart' as copies;
import 'package:frisk/src/products/products.dart' as products;
import 'package:frisk/src/rust/api/about.dart';
import 'package:frisk/src/rust/api/app.dart' as core;
import 'package:frisk/src/rust/api/peers.dart' as net;
import 'package:frisk/src/rust/frb_generated.dart';
import 'package:frisk/src/rust/third_party/frisk_core/app/view.dart';
import 'package:frisk/src/shell.dart';
import 'package:frisk/src/sync/sync.dart';
import 'package:frisk/src/ui/widgets.dart' show dayText, n0;
import 'package:integration_test/integration_test.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:material_ui/material_ui.dart';

/// Runs on a real device or desktop with the real Rust library and database:
/// `flutter test integration_test` (on Linux CI under xvfb).
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  // a tap that lands on something else is a bug, not a warning
  WidgetController.hitTestWarningShouldBeFatal = true;
  setUpAll(() async {
    await initializeDateFormatting();
    await RustLib.init();
  });

  /// Waits until something is so. The core answers in its own time, which
  /// `pumpAndSettle` knows nothing of, and a busy computer takes longer.
  Future<bool> until(
    WidgetTester t,
    bool Function() so, {
    int seconds = 20,
  }) async {
    final waited = Stopwatch()..start();
    while (!so() && waited.elapsed.inSeconds < seconds) {
      await t.pump(const Duration(milliseconds: 50));
    }
    return so();
  }

  Future<void> seen(WidgetTester t, Finder f) async {
    await until(t, () => f.evaluate().isNotEmpty);
    expect(f, findsWidgets);
  }

  /// Scrolls the page until something is on it: down first, then back up. Twice
  /// if need be: the page may not have been there yet.
  Future<Finder> reach(WidgetTester t, Finder f) async {
    for (var round = 0; round < 2; round++) {
      for (final step in [-250.0, 250.0]) {
        for (var i = 0; i < 25 && f.evaluate().isEmpty; i++) {
          await t.drag(find.byType(ListView).last, Offset(0, step));
          await t.pumpAndSettle();
        }
      }
      if (f.evaluate().isNotEmpty) break;
      await until(t, () => f.evaluate().isNotEmpty, seconds: 10);
    }
    await t.ensureVisible(f.last);
    await t.pumpAndSettle();
    return f.last;
  }

  Future<void> press(WidgetTester t, Finder f) async {
    await seen(t, f);
    await t.tap(f);
    await t.pumpAndSettle();
  }

  Future<void> tapText(WidgetTester t, String text) async {
    var f = await reach(t, find.text(text));
    // what is above may still be loading and move it: then it is found anew
    for (var i = 0; i < 20 && f.hitTestable().evaluate().isEmpty; i++) {
      await t.pump(const Duration(milliseconds: 100));
      f = await reach(t, find.text(text));
    }
    await t.tap(f);
    await t.pumpAndSettle();
  }

  Future<void> type(WidgetTester t, String label, String text) async =>
      t.enterText(await reach(t, find.widgetWithText(TextField, label)), text);

  /// Waits without needing the screen to stand still (a live camera doesn't).
  Future<void> settle(WidgetTester t) async {
    for (var i = 0; i < 15; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
  }

  Future<void> back(WidgetTester t) async {
    await t.tap(find.byType(BackButton).last);
    await t.pumpAndSettle();
  }

  Future<void> section(WidgetTester t, IconData icon) async {
    await seen(t, find.byIcon(icon));
    await t.tap(find.byIcon(icon).first);
    await t.pumpAndSettle();
  }

  Future<void> aDay(WidgetTester t) async {
    final dir = await Directory.systemTemp.createTemp('frisk-test');
    addTearDown(() => dir.delete(recursive: true));
    await core.openApp(dir: dir.path);
    copies.testFolder = dir.path;
    await Language.choose('sv'); // whatever the computer speaks
    final reported = await about();
    expect(reported.sqliteVersion, startsWith('3.'));
    await t.pumpWidget(FriskApp(about: reported));
    await t.pumpAndSettle();
    await seen(t, find.text('Idag'));

    // ---- an ingredient of one's own
    await section(t, Icons.eco_outlined);
    await tapText(t, 'Ny ingrediens');
    await type(t, 'Namn', 'havregryn');
    await type(t, 'kcal', '370');
    await type(t, '1 dl väger (g)', '35');
    await tapText(t, 'Spara');
    await seen(t, find.text('Havregryn'));
    await back(t);

    // ---- a recipe with it
    await section(t, Icons.menu_book_outlined);
    await tapText(t, 'Nytt recept');
    await type(t, 'Titel', 'Gröt');
    await type(t, 'Antal', '2');
    await type(t, 'Ingredienser', '2 dl havregryn\n4 dl vatten');
    await type(t, 'Gör så här', 'Koka {havregryn} i {vatten}.');
    await tapText(t, 'Spara');
    await reach(t, find.textContaining('Koka 2 dl havregryn i 4 dl vatten.'));
    await t.tap(await reach(t, find.byTooltip('Fler')));
    await t.pumpAndSettle();
    await reach(t, find.textContaining('Koka 3 dl havregryn i 6 dl vatten.'));

    // ---- logged from its page: 2 dl × 35 g × 3,7 kcal / 2 = 130 kcal
    await tapText(t, 'Logga');
    await seen(t, find.text('130 kcal'));
    await press(t, find.text('Lunch').last);
    await tapText(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal, 130);

    // ---- its ingredients on a new list
    await tapText(t, 'Handla');
    await type(t, 'Listans namn', 'Veckan');
    await tapText(t, 'Spara');
    final lists = await core.lists();
    expect(
      (lists.single.name, lists.single.left),
      ('Veckan', 1),
    ); // not the water

    // ---- saved in a new weekly menu, on Friday, for as many as shown
    await tapText(t, 'Spara');
    await tapText(t, 'Ny samling');
    await tapText(t, 'Planera per dag');
    await tapText(t, 'Spara'); // named after the week by itself
    await press(t, find.byTooltip('fredag'));
    await t.tapAt(const Offset(20, 20));
    await t.pumpAndSettle();
    await reach(t, find.text('Sparat'));
    await back(t);
    await tapText(t, 'Samlingar');
    await tapText(t, 'Denna vecka · 1 rätt');
    final menu = (await core.collections(today: dayNow())).single;
    Future<String> plan() async {
      final c = await core.collectionView(id: menu.id, today: dayNow());
      return [
        for (final d in c.days)
          for (final i in d.items) '${d.weekday} ${i.title} ${i.servings}',
      ].join(', ');
    }

    expect(await plan(), '5 Gröt 3.0');
    await t.tap(await reach(t, find.byTooltip('Lägg till: fredag')));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField).last, 'Hämtmat');
    await t.pumpAndSettle();
    await tapText(t, 'Lägg till som text');
    expect(await plan(), '5 Gröt 3.0, 5 Hämtmat 0.0');
    // dragged above the other one, by mouse or by press and hold
    await reach(t, find.text('Hämtmat'));
    final hold = await t.startGesture(t.getCenter(find.text('Hämtmat')));
    await t.pump(const Duration(milliseconds: 600));
    await hold.moveBy(const Offset(0, -20));
    await t.pump();
    await hold.moveTo(
      t.getTopLeft(find.byTooltip('Ändra Gröt')) + const Offset(-60, 4),
    );
    await t.pump();
    await hold.up();
    await t.pumpAndSettle();
    expect(await plan(), '5 Hämtmat 0.0, 5 Gröt 3.0');
    // another day from its sheet; away and back
    await t.tap(await reach(t, find.byTooltip('Ändra Hämtmat')));
    await t.pumpAndSettle();
    await press(t, find.byTooltip('tisdag'));
    expect(await plan(), '2 Hämtmat 0.0, 5 Gröt 3.0');
    await tapText(t, 'Ta bort');
    expect(await plan(), '5 Gröt 3.0');
    await tapText(t, 'Ångra');
    expect(await plan(), '2 Hämtmat 0.0, 5 Gröt 3.0');
    // opens for as many as planned; all of it on the list
    await tapText(t, 'Gröt');
    await reach(t, find.textContaining('Koka 3 dl havregryn i 6 dl vatten.'));
    await back(t);
    await press(t, find.byTooltip('Lägg allt på en inköpslista'));
    await tapText(t, 'Veckan');
    final bought = await core.listView(id: lists.single.id);
    expect(bought.sections.single.items.single.amount, '6 dl');
    await back(t);
    await back(t);

    // ---- the day shows it; taking it away can be undone
    await section(t, Icons.local_fire_department_outlined);
    await seen(t, find.text('Gröt'));
    await tapText(t, 'Gröt');
    await tapText(t, 'Ta bort');
    expect((await core.dayView(day: dayNow())).kcal, 0);
    await tapText(t, 'Ångra');
    expect((await core.dayView(day: dayNow())).kcal, 130);

    // ---- more of an ingredient this time only: 2 dl eaten, not 1; and back again
    await tapText(t, 'Gröt');
    await tapText(t, 'Ändra ingredienser');
    await seen(t, find.text('1 dl · 35 g'));
    await tapText(t, 'Havregryn');
    await type(t, 'Mängd', '2');
    await tapText(t, 'Klar');
    await seen(t, find.text('2 dl · 70 g · ändrad'));
    await seen(t, find.text('259 kcal'));
    await tapText(t, 'Spara');
    expect((await core.dayView(day: dayNow())).kcal, 259);
    await reach(t, find.textContaining('ändrad'));
    await tapText(t, 'Gröt');
    await tapText(t, 'Ändra ingredienser');
    await tapText(t, 'Som i receptet');
    await tapText(t, 'Spara');
    expect((await core.dayView(day: dayNow())).kcal, 130);
    expect(find.textContaining('ändrad'), findsNothing);

    // ---- a barcode: asked for, added, logged; the next time it is known
    final asked = <String>[];
    products.fetchText = (url) async {
      asked.add(url);
      return '{"status":1,"product":{"code":"7310865004703",'
          '"product_name_sv":"Havregryn extra","brands":"Axa","quantity":"150 g",'
          '"nutriments":{"energy-kcal_100g":360,"proteins_100g":13}}}';
    };
    Future<void> scan() async {
      await t.tap(await reach(t, find.byTooltip('Lägg till mellanmål')));
      await t.pumpAndSettle();
      await t.tap(find.byTooltip('Skanna streckkod'));
      await settle(t);
      final digits = find.widgetWithText(TextField, 'Skriv siffrorna');
      await seen(t, digits);
      // the last one wrong: refused by the core, which must not take the app down
      await t.enterText(digits, '7310865004704');
      await t.tap(find.byTooltip('Sök'));
      await settle(t);
      await seen(t, find.textContaining('Siffrorna stämmer inte'));
      // a slow computer may not have been ready for it: then once more
      for (var i = 0; i < 3 && digits.evaluate().isNotEmpty; i++) {
        await t.enterText(digits, '7310865004703');
        await t.pump();
        await t.tap(find.byTooltip('Sök'));
        await settle(t);
        await until(t, () => digits.evaluate().isEmpty, seconds: 5);
      }
    }

    await scan();
    await until(t, () => asked.isNotEmpty);
    expect(asked.single, contains('openfoodfacts.org'));
    await seen(t, find.text('Axa Havregryn extra'));
    await seen(t, find.text('Är en sorts havregryn'));
    await tapText(t, 'Spara');
    await seen(t, find.text('540 kcal')); // a 150 g pack
    await tapText(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal, 130 + 540);
    await scan();
    expect(asked.length, 1);
    await seen(t, find.text('540 kcal'));
    await tapText(t, 'Logga');

    // ---- the calendar: another day and back
    final title = find.descendant(
      of: find.byType(AppBar),
      matching: find.byIcon(Icons.expand_more),
    );
    await t.tap(title);
    await t.pumpAndSettle();
    await seen(t, find.text('Loggat')); // no goal to judge by
    await press(t, find.byTooltip('Föregående månad'));
    final other = dayText(
      DateTime(DateTime.now().year, DateTime.now().month, 0),
    );
    await press(t, find.byKey(ValueKey(other)));
    expect(find.text('Idag'), findsNothing);
    await t.tap(title);
    await t.pumpAndSettle();
    await tapText(t, 'Idag');

    // ---- the trends, from the same entries
    await tapText(t, 'Trender');
    await reach(t, find.text('1 av 7 dagar loggade'));
    await reach(t, find.text('${n0(1210)} kcal'));
    await t.tap(await reach(t, find.byTooltip('Visa som tabell')));
    await t.pumpAndSettle();
    await reach(t, find.text(n0(1210)));
    await reach(t, find.textContaining('Axa Havregryn extra'));
    await tapText(t, 'Protein');
    await tapText(t, 'Ett år');
    await reach(t, find.text('Varje stapel är en vecka.'));
    await back(t);

    // ---- the recipe with the product just added, a kind of its oats: 252 / 2
    await section(t, Icons.menu_book_outlined);
    await tapText(t, 'Gröt');
    await t.tap(await reach(t, find.byTooltip('Välj i stället för havregryn')));
    await t.pumpAndSettle();
    await tapText(t, 'Axa Havregryn extra');
    await reach(t, find.textContaining('→'));
    await tapText(t, 'Logga');
    await seen(t, find.text('126 kcal'));
    await tapText(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal, 1210 + 126);
    await back(t);

    // ---- two photos of it: read upright, turned, cropped, the second one first
    photos.pickPhotos = ({required camera}) async => [
      base64Decode(_photo),
      Uint8List.fromList([1, 2, 3]), // not a photo: said, and the rest kept
    ];
    Future<void> edit() async {
      await press(t, find.byTooltip('Redigera'));
    }

    Future<void> addPhoto() async {
      await press(t, find.bySemanticsLabel('Lägg till bild'));
      if (Platform.isIOS || Platform.isAndroid) await tapText(t, 'Välj bilder');
      await settle(t);
    }

    Future<List<PhotoView>> saved() async {
      await press(t, find.text('Spara').last);
      final id = (await core.recipes(q: 'gröt')).single.id;
      return (await core.recipe(id: id)).photos;
    }

    await tapText(t, 'Gröt');
    await edit();
    await addPhoto();
    await seen(t, find.text('Bilden går inte att läsa.'));
    await addPhoto();
    ScaffoldMessenger.of(t.element(find.byType(Scaffold).last))
        .clearSnackBars();
    await t.pumpAndSettle();
    await press(t, find.bySemanticsLabel('Bild 2'));
    await tapText(t, 'Beskär och vrid');
    await settle(t);
    await press(t, find.byTooltip('Vrid åt höger'));
    await tapText(t, '1:1');
    await tapText(t, 'Fritt');
    await t.drag(
      find.byKey(const ValueKey(Grip.topLeft)),
      const Offset(60, 40),
    );
    await t.pumpAndSettle();
    await tapText(t, 'Klar');
    await press(t, find.bySemanticsLabel('Bild 2'));
    await tapText(t, 'Gör till omslag');
    var shown = await saved();
    expect([for (final p in shown) p.quarterTurns], [1, 0]);
    expect(shown.first.crop!.w, lessThan(0.5));
    expect(shown.last.crop, null);
    final file0 = await decodeImageFromList(
      File(shown.last.path).readAsBytesSync(),
    );
    expect((file0.width, file0.height), (32, 64)); // it lay down in the file
    await edit();
    await press(t, find.bySemanticsLabel('Omslag'));
    await tapText(t, 'Ta bort bilden');
    shown = await saved();
    expect([for (final p in shown) p.quarterTurns], [0]);
    await back(t);

    // ---- eating out: a dish made while logging, from 2 dl of the oats (259 kcal)
    // and what a restaurant adds (120)
    await section(t, Icons.local_fire_department_outlined);
    await t.tap(await reach(t, find.byTooltip('Lägg till lunch')));
    await t.pumpAndSettle();
    await tapText(t, 'Äta ute');
    await tapText(t, 'Ny rätt');
    await type(t, 'Ställe', 'Caféet');
    await type(t, 'Rätt', 'Grötfrukost');
    await tapText(t, 'Räknat på ingredienser');
    await tapText(t, 'Lägg till ingrediens');
    await t.enterText(find.byType(TextField).last, 'havregryn');
    await t.pumpAndSettle();
    await tapText(t, 'Havregryn');
    await tapText(t, 'dl');
    await type(t, 'Mängd', '2');
    await tapText(t, 'Lägg till');
    await reach(t, find.text('379 kcal/portion'));
    await tapText(t, 'Spara');
    await seen(t, find.text('379 kcal'));
    await tapText(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal.round(), 1210 + 126 + 379);
    // its page: the number from the place instead; away and back
    await section(t, Icons.eco_outlined);
    await tapText(t, 'Äta ute');
    await press(t, find.text('Caféet').first);
    await tapText(t, 'Grötfrukost');
    await reach(t, find.text('2 dl'));
    await press(t, find.byTooltip('Redigera'));
    await tapText(t, 'Från stället');
    await type(t, 'kcal', '400');
    await tapText(t, 'Spara');
    await reach(t, find.text('400 kcal/portion · Från stället'));
    await t.tap(find.byIcon(Icons.adaptive.more).last);
    await t.pumpAndSettle();
    await tapText(t, 'Ta bort');
    await seen(t, find.text('Inga rätter än'));
    await tapText(t, 'Ångra');
    await seen(t, find.text('Grötfrukost'));
    await back(t);
    await back(t);

    // ---- Balans: a bar opened, with its advice; and nothing to suggest without dinners
    await section(t, Icons.person_outline);
    await tapText(t, 'Balans');
    await tapText(t, 'Balansmål');
    await tapText(t, 'Fisk');
    await type(t, 'Mål', '3');
    await tapText(t, 'Spara');
    await seen(t, find.text('3 dagar i veckan'));
    await back(t);
    await seen(t, find.text('1 eget mål'));
    await section(t, Icons.local_fire_department_outlined);
    await tapText(t, 'Mer av');
    await tapText(t, 'Fisk (dagar)');
    await seen(t, find.text('0 av 3 dagar den senaste veckan'));
    await tapText(t, 'Alla kostråd');
    await reach(t, find.textContaining('minst 500 gram om dagen'));
    await back(t);
    await section(t, Icons.menu_book_outlined);
    await press(t, find.byTooltip('Föreslå en rätt'));
    await seen(t, find.textContaining('Det finns inga lunch-'));
    ScaffoldMessenger.of(t.element(find.byType(Scaffold).last))
        .clearSnackBars();
    await t.pumpAndSettle();

    // ---- by ingredient, collection and what is in it
    await t.enterText(find.byType(TextField).last, 'havre');
    await t.pumpAndSettle();
    await press(t, find.widgetWithText(ActionChip, 'Havregryn  1'));
    await seen(t, find.widgetWithText(InputChip, 'Havregryn'));
    await press(t, find.byTooltip('Filtrera'));
    await tapText(t, 'Sparade  1');
    await press(t, find.text('Visa 1 recept').last);
    await seen(t, find.widgetWithText(InputChip, 'Sparade'));
    await press(t, find.text('A–Ö').last);
    await press(t, find.widgetWithText(ChoiceChip, 'kcal'));
    await seen(t, find.text('Minst kcal'));
    await press(t, find.text('Rensa').last);
    await until(t, () => find.byType(InputChip).evaluate().isEmpty);
    await press(t, find.text('Minst kcal').last);
    await press(t, find.widgetWithText(ChoiceChip, 'A–Ö'));

    // ---- a tool, made while editing the recipe that needs it
    await press(t, find.text('Gröt').last);
    await press(t, find.byTooltip('Redigera'));
    await tapText(t, 'Lägg till redskap');
    await tapText(t, 'Nytt redskap');
    await type(t, 'Namn', 'kastrull');
    await tapText(t, 'Spara');
    await reach(t, find.widgetWithText(InputChip, 'Kastrull'));
    await tapText(t, 'Kastrull');
    await type(t, 'Hur många?', '2');
    await tapText(t, 'Klar');
    await seen(t, find.widgetWithText(InputChip, 'Kastrull ×2'));
    await tapText(t, 'Spara');
    await reach(t, find.text('Kastrull ×2'));
    await tapText(t, 'Kastrull ×2');
    await seen(t, find.text('Köksredskap'));
    await seen(t, find.text('Gröt'));
    await back(t);
    await back(t);

    // ---- the recipe in a file, opened like one someone sent
    final porridge = (await core.recipes(q: 'gröt')).single.id;
    final sent = '${dir.path}/${core.shareName(title: 'Gröt')}';
    await core.shareRecipe(id: porridge, path: sent);
    Future<void> opened() async {
      if (Platform.isLinux || Platform.isWindows) {
        openFrisk(t.element(find.byType(Shell)), sent);
      } else {
        // as the platform's side says it
        t.binding.channelBuffers.push(
          'frisk/files',
          const StandardMethodCodec().encodeMethodCall(
            MethodCall('open', sent),
          ),
          (_) {},
        );
      }
      await seen(t, find.text('Ett recept till dig'));
      await t.pumpAndSettle();
    }

    await opened();
    await press(t, find.text('Visa receptet'));
    await seen(t, find.byTooltip('Dela receptet'));
    await back(t);
    await core.deleteRecipe(id: porridge);
    await opened();
    await press(t, find.text('Lägg till i mina recept'));
    await seen(t, find.byTooltip('Dela receptet'));
    await back(t);
    expect((await core.recipes(q: 'gröt')).single.id, porridge);

    // ---- the oats: Livsmedelsverket's values, a duplicate, and something made of them
    Future<void> choose(String what) async {
      await t.tap(find.byIcon(Icons.adaptive.more).last);
      await t.pumpAndSettle();
      await tapText(t, what);
    }

    Future<void> newOne(String name) async {
      await tapText(t, 'Ny ingrediens');
      await type(t, 'Namn', name);
      await tapText(t, 'Spara');
      await seen(t, find.text('Näringsvärden saknas.'));
      await t.pumpAndSettle();
    }

    await section(t, Icons.eco_outlined);
    await t.enterText(find.byType(TextField).last, 'havregryn');
    await t.pumpAndSettle();
    await press(t, find.widgetWithText(ListTile, 'Havregryn').first);
    await choose('Värden från Livsmedelsverket');
    await press(t, find.textContaining('kcal/100 g').first);
    await seen(t, find.text('Det här ändras, per 100 g:'));
    await tapText(t, 'Använd');
    await seen(t, find.textContaining('Från Livsmedelsverket: Havre'));
    await back(t);
    await newOne('Havre');
    await choose('Slå ihop med en annan');
    await t.enterText(find.byType(TextField).last, 'havregryn');
    await t.pumpAndSettle();
    await press(t, find.widgetWithText(ListTile, 'Havregryn').last);
    await seen(t, find.text('Slå ihop havre med havregryn?'));
    await press(t, find.widgetWithText(FilledButton, 'Slå ihop'));
    await seen(t, find.textContaining('Från Livsmedelsverket: Havre'));
    expect(
      (await core.library_(q: 'havre')).map((g) => g.name),
      isNot(contains('Havre')),
    );
    await back(t);
    await newOne('Müsli');
    await tapText(t, 'Gjord av andra ingredienser');
    await tapText(t, 'Lägg till ingrediens');
    await t.enterText(find.byType(TextField).last, 'havregryn');
    await t.pumpAndSettle();
    await press(t, find.widgetWithText(ListTile, 'Havregryn').last);
    await press(t, find.widgetWithText(FilledButton, 'Lägg till'));
    await seen(t, find.textContaining('Ingredienserna väger'));
    await tapText(t, 'Spara');
    await seen(t, find.text('Räknat på ingredienser'));
    await choose('Ta bort');
    await press(t, find.widgetWithText(FilledButton, 'Ta bort'));
    await until(t, () => find.text('Gjord av').evaluate().isEmpty);
    expect(await core.library_(q: 'müsli'), isEmpty);
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField).last, '');
    await t.pumpAndSettle();

    // ---- the day's copy, and back to it after something went wrong
    final eaten = (await core.dayView(day: dayNow())).kcal;
    await copies.makeCopy();
    expect(copies.copyProblem.value, null);
    await core.deleteRecipe(id: (await core.recipes(q: 'gröt')).single.id);
    await core.deletePlace(id: (await core.out(q: '')).places.single.id);
    await section(t, Icons.person_outline);
    await reach(t, find.text('Senaste kopian: idag'));
    await tapText(t, 'Gå tillbaka till en kopia');
    await tapText(t, 'Idag');
    await tapText(t, 'Gå tillbaka');
    final again = (await core.recipes(q: 'gröt')).single;
    expect(again.photo, isNotNull);
    expect((await core.out(q: '')).places.single.dishes, 1);
    expect((await core.dayView(day: dayNow())).kcal, eaten);

    // ---- through a folder: here it is this device alone, but all of it is there
    final shared = await Directory('${dir.path}/moln').create();
    unawaited(
      Syncing.instance.choose(t.element(find.byType(Shell)), dir: shared.path),
    );
    await seen(t, find.text('Synka genom den här mappen?'));
    await press(t, find.widgetWithText(FilledButton, 'Synka'));
    await until(t, () => Syncing.instance.last != null);
    expect(Syncing.instance.problem, null);
    await reach(t, find.textContaining('Synkat idag'));
    await reach(t, find.text('den här'));
    expect(
      Directory('${shared.path}/Frisk-synk/photos').listSync(),
      isNotEmpty,
    );
    await tapText(t, 'Sluta synka');
    await press(t, find.widgetWithText(FilledButton, 'Sluta synka'));
    await reach(t, find.text('Välj mapp att synka genom'));

    // ---- an invitation for someone else, and whom a list is shared with
    await tapText(t, 'Anslut någon annan');
    await type(t, 'Namn', 'Kim');
    await tapText(t, 'Spara');
    await until(
      t,
      // below the edge of a low window
      () =>
          find.text('Kopiera koden', skipOffstage: false).evaluate().isNotEmpty,
      seconds: 60,
    );
    await reach(t, find.text('Kopiera koden'));
    await t.tap(find.byType(CloseButton).last);
    await t.pumpAndSettle();
    expect((await net.peers()).view.myName, 'Kim');
    final code = (await net.invite(own: true, name: 'Test')).code;
    expect((await net.lookAtInvitation(code: code)).own, true);
    await expectLater(
      net.acceptInvitation(code: code, name: 'Test'),
      throwsA(predicate((e) => '$e'.contains('oneself'))),
    );
    await section(t, Icons.shopping_cart_outlined);
    await press(t, find.widgetWithText(ListTile, 'Veckan').first);
    await choose('Dela med …');
    await seen(t, find.text('Anslut först den du vill dela med.'));
    await t.tapAt(const Offset(20, 60));
    await t.pumpAndSettle();
    await back(t);
    await section(t, Icons.person_outline);

    // ---- in English, and back
    await tapText(t, 'English');
    await seen(t, find.text('Shopping'));
    await section(t, Icons.eco_outlined);
    await seen(t, find.text('Eating out'));
    expect((await core.categories()).first.name, isNot('Pasta, ris och gryn'));
    await section(t, Icons.person_outline);
    await tapText(t, 'Svenska');
    await seen(t, find.text('Handla'));

    // ---- everything in one file, and back
    final file = '${dir.path}/kopia.frisk';
    await core.writeBackup(path: file);
    final r = await core.mergeBackup(path: file);
    expect(r.changes, 0); // all of it is here already
  }

  // an ingredient, a recipe, the log, a list
  testWidgets('a day with the app', aDay);
  if (!Platform.isIOS && !Platform.isAndroid) {
    testWidgets('a day with the app, the size of a phone', (t) async {
      t.view
        ..devicePixelRatio = 1
        ..physicalSize = const Size(375, 667);
      addTearDown(t.view.reset);
      await aDay(t);
    });
  }
}

String dayNow() => DateTime.now().toIso8601String().substring(0, 10);

/// 64 × 32, red beside blue, marked by the camera as turned (EXIF 6).
const _photo =
    '/9j/4AAQSkZJRgABAQAAAQABAAD/4QAiRXhpZgAATU0AKgAAAAgAAQESAAMAAAABAAYAAA'
    'AAAAD/2wBDAA0JCgsKCA0LCgsODg0PEyAVExISEyccHhcgLikxMC4pLSwzOko+MzZGNywt'
    'QFdBRkxOUlNSMj5aYVpQYEpRUk//2wBDAQ4ODhMREyYVFSZPNS01T09PT09PT09PT09PT0'
    '9PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT09PT0//wAARCAAgAEADASIAAhEB'
    'AxEB/8QAFQABAQAAAAAAAAAAAAAAAAAAAAX/xAAUEAEAAAAAAAAAAAAAAAAAAAAA/8QAFw'
    'EBAQEBAAAAAAAAAAAAAAAAAAYHBf/EABQRAQAAAAAAAAAAAAAAAAAAAAD/2gAMAwEAAhED'
    'EQA/AIQDnLEABLAaEhgAFQBnq5AASwGhIYAB/9k=';
