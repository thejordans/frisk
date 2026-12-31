import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/main.dart';
import 'package:frisk/src/files/incoming.dart';
import 'package:frisk/src/food/food_page.dart';
import 'package:frisk/src/library/tools_page.dart';
import 'package:frisk/src/log/log_page.dart';
import 'package:frisk/src/log/trends_page.dart';
import 'package:frisk/src/photos/crop.dart';
import 'package:frisk/src/photos/photos_field.dart';
import 'package:frisk/src/photos/pick.dart' as photos;
import 'package:frisk/src/language.dart';
import 'package:frisk/src/profile/copies.dart' as copies;
import 'package:frisk/src/products/products.dart' as products;
import 'package:frisk/src/rust/api/about.dart';
import 'package:frisk/src/rust/api/app.dart' as core;
import 'package:frisk/src/rust/api/peers.dart' as net;
import 'package:frisk/src/rust/api/training.dart' as training;
import 'package:frisk/src/rust/frb_generated.dart';
import 'package:frisk/src/rust/third_party/frisk_core/app/view.dart';
import 'package:frisk/src/shell.dart';
import 'package:frisk/src/sync/sync.dart';
import 'package:frisk/src/training/set_form.dart' show DistanceRow;
import 'package:frisk/src/training/reminder.dart';
import 'package:frisk/src/training/trainer.dart';
import 'package:frisk/src/training/training_page.dart';
import 'package:frisk/src/ui/movable.dart';
import 'package:frisk/src/ui/trend_chart.dart';
import 'package:frisk/src/ui/widgets.dart';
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

  /// Until the screen stands still. Something that never does is a fault, said at once.
  Future<void> rest(WidgetTester t) => t.pumpAndSettle(
    const Duration(milliseconds: 40),
    EnginePhase.sendSemanticsUpdate,
    const Duration(seconds: 15),
  );

  /// Where the test is: each step with FRISK_TRACE=1, the last ones when it fails.
  final steps = <String>[];
  void trace(Object what) {
    final step = '${DateTime.now().toIso8601String().substring(14, 21)} $what';
    steps.add(step);
    if (Platform.environment['FRISK_TRACE'] != null) debugPrint('· $step');
  }

  /// Says how far it came and what was on the screen, where nobody was looking.
  Future<void> told(Future<void> Function() run) async {
    steps.clear();
    try {
      // before whoever runs it gives up: then nobody would hear where it stopped
      await run().timeout(const Duration(minutes: 11));
    } catch (_) {
      final shown = [
        for (final e in find.byType(Text).hitTestable().evaluate())
          (e.widget as Text).data ?? (e.widget as Text).textSpan?.toPlainText(),
      ];
      debugPrint('The last steps:\n${steps.reversed.take(8).join('\n')}');
      debugPrint('On the screen: ${shown.join(' | ')}');
      rethrow;
    }
  }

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

  /// What scrolls up and down in the page or sheet on top.
  ScrollPosition? pageScroll() {
    ScrollPosition? tallest;
    var height = 0.0;
    for (final e in find.byType(Scrollable).evaluate()) {
      final s = (e as StatefulElement).state as ScrollableState;
      if (s.axisDirection != AxisDirection.down ||
          !s.position.hasContentDimensions ||
          e.findAncestorWidgetOfExactType<EditableText>() != null) {
        continue;
      }
      final box = e.renderObject! as RenderBox;
      final hit = HitTestResult();
      final at = box.localToGlobal(box.size.center(Offset.zero));
      WidgetsBinding.instance.hitTestInView(hit, at, View.of(e).viewId);
      // not one under a sheet, nor a table inside the page
      if (box.size.height > height && hit.path.any((x) => x.target == box)) {
        height = box.size.height;
        tallest = s.position;
      }
    }
    return tallest;
  }

  /// Scrolls until something is on the page, and away from its edges, where buttons
  /// float over it: down first, then from the top. Twice if need be: the page may not
  /// have been there yet.
  Future<Finder> reach(WidgetTester t, Finder f) async {
    trace(f.describeMatch(Plurality.one));
    for (var round = 0; round < 3 && f.evaluate().isEmpty; round++) {
      for (var i = 0; i < 6 * (round + 1) && f.evaluate().isEmpty; i++) {
        await t.pump(const Duration(milliseconds: 50));
      }
      if (f.evaluate().isNotEmpty) break;
      for (final from in [null, 0.0]) {
        if (from != null) pageScroll()?.jumpTo(from);
        await rest(t);
        for (var i = 0; i < 40 && f.evaluate().isEmpty; i++) {
          final p = pageScroll();
          if (p == null || p.pixels >= p.maxScrollExtent) break;
          p.jumpTo((p.pixels + 250).clamp(0, p.maxScrollExtent));
          await rest(t);
        }
        if (f.evaluate().isNotEmpty) break;
      }
    }
    await seen(t, f);
    await Scrollable.ensureVisible(t.element(f.last), alignment: 0.4);
    await rest(t);
    return f.last;
  }

  Future<void> press(WidgetTester t, Finder f) async {
    trace(f.describeMatch(Plurality.one));
    await seen(t, f);
    await until(t, () => f.hitTestable().evaluate().isNotEmpty, seconds: 8);
    await t.tap(f.hitTestable().last);
    await rest(t);
  }

  /// Taps something that may be further down, or under what floats over the page.
  Future<void> tapOn(WidgetTester t, Finder f) async {
    var g = await reach(t, f);
    for (var i = 0; i < 20 && g.hitTestable().evaluate().isEmpty; i++) {
      await t.pump(const Duration(milliseconds: 250));
      g = await reach(t, f);
    }
    await t.tap(g);
    await rest(t);
  }

  /// The keyboard comes up, where none does by itself.
  void keyboard(WidgetTester t, {required bool up}) {
    if (Platform.isIOS || Platform.isAndroid) return;
    up
        ? t.view.viewInsets = FakeViewPadding(
            bottom: 300 * t.view.devicePixelRatio,
          )
        : t.view.resetViewInsets();
  }

  final amountField = find.byKey(const ValueKey('amount'));

  Finder rich(String text) => find.textContaining(text, findRichText: true);

  Future<void> tapText(WidgetTester t, String text) =>
      tapOn(t, find.text(text));

  /// The main button of a sheet or a page, not a heading that says the same.
  Future<void> button(WidgetTester t, String text) =>
      tapOn(t, find.widgetWithText(FilledButton, text));

  /// Something to do on a page: a round button on a phone, words on a wide screen.
  Future<void> tool(WidgetTester t, String name) async {
    final f = find.byWidgetPredicate(
      (w) =>
          (w is Tooltip && w.message == name) || (w is Text && w.data == name),
    );
    pageScroll()?.jumpTo(0);
    await rest(t);
    await press(t, f);
  }

  /// A filter that is on, at the top of the page: in a low window the page goes down
  /// to what the filter shows.
  Future<void> chip(WidgetTester t, String name) async {
    final f = find.widgetWithText(InputChip, name);
    await until(t, () {
      if (f.evaluate().isEmpty) pageScroll()?.jumpTo(0);
      return f.evaluate().isNotEmpty;
    });
    expect(f, findsOneWidget);
    await rest(t);
  }

  /// A field by the words over it.
  Finder field(String label) => find.byWidgetPredicate(
    (w) =>
        (w is TextBox && (w.label == label || w.hint == label)) ||
        (w is NumberField && w.label == label),
  );

  /// Types, asking for the keyboard each time: a Mac's window can lose it, and
  /// `enterText` doesn't ask twice for the same field, so what it types is dropped.
  Future<void> write(WidgetTester t, Finder f, String text) async {
    t.binding.focusedEditable = null;
    await t.enterText(f, text);
    await t.pump();
  }

  Future<void> type(WidgetTester t, String label, String text) async {
    final f = await reach(t, field(label));
    await write(
      t,

      find.descendant(of: f, matching: find.byType(TextField)),
      text,
    );
    await rest(t);
  }

  Future<void> amount(WidgetTester t, String text, {String? unit}) async {
    await write(t, await reach(t, find.byKey(const ValueKey('amount'))), text);
    await rest(t);
    if (unit == null) return;
    await tapOn(
      t,
      find.descendant(
        of: find.byType(AmountRow),
        matching: find.byType(DropdownButton<String?>),
      ),
    );
    await press(t, find.text(unit));
  }

  Future<void> search(WidgetTester t, String text) async {
    await write(t, await reach(t, find.byType(SearchField)), text);
    await rest(t);
  }

  /// Waits without needing the screen to stand still (a live camera doesn't).
  Future<void> settle(WidgetTester t) async {
    for (var i = 0; i < 15; i++) {
      await t.pump(const Duration(milliseconds: 100));
    }
  }

  /// The way back at the top of the page.
  Future<void> back(WidgetTester t) =>
      tapOn(t, find.byKey(const ValueKey('back')));

  Future<void> close(WidgetTester t) => press(t, find.byTooltip('Stäng'));

  /// To a section, by the menu: behind a button on a phone.
  Future<void> section(WidgetTester t, Part part) async {
    // what was said last lies over the buttons for a while
    ScaffoldMessenger.of(t.element(find.byType(Shell))).clearSnackBars();
    await rest(t);
    final menu = find.byIcon(Ic.menu);
    if (menu.evaluate().isNotEmpty) await press(t, menu);
    await press(t, find.byKey(ValueKey(part)));
  }

  /// A part of Mat: in the menu on a wide screen, over the page on a phone.
  Future<void> food(WidgetTester t, Food f) async {
    await section(t, Part.food);
    FoodQuery.instance.clear();
    await rest(t);
    if (find.byKey(ValueKey(f)).evaluate().isNotEmpty) {
      await press(t, find.byKey(ValueKey(f)));
    } else {
      pageScroll()?.jumpTo(0);
      await rest(t);
      await press(
        t,
        find.descendant(
          of: find.byType(PageTabs),
          matching: rich(['Recept', 'Ingredienser', 'Ute', 'Planera'][f.index]),
        ),
      );
    }
  }

  /// Something under ⋯.
  Future<void> more(WidgetTester t, String what) async {
    await tool(t, 'Mer');
    await press(t, find.text(what));
  }

  /// Mat's own search.
  Future<void> lookFor(WidgetTester t, String q) async {
    FoodQuery.instance.text.text = q;
    await until(t, () => FoodQuery.instance.found != null);
    await rest(t);
  }

  Future<void> quiet(WidgetTester t) async {
    ScaffoldMessenger.of(t.element(find.byType(Shell))).clearSnackBars();
    await rest(t);
  }

  Future<void> aDay(WidgetTester t) async {
    final dir = await Directory.systemTemp.createTemp('frisk-test');
    addTearDown(() => dir.delete(recursive: true));
    await core.openApp(dir: dir.path);
    copies.testFolder = dir.path;
    await Language.choose('sv'); // whatever the computer speaks
    logDay.value = dayNow();
    for (final tab in Frame.instance.tabs.values) {
      tab.value = 0;
    }
    Frame.instance.part.value = Part.log;
    FoodQuery.instance.clear();
    TrainingQuery.instance.clear();
    await Trainer.instance.gone();
    final reported = await about();
    expect(reported.sqliteVersion, startsWith('3.'));
    await t.pumpWidget(FriskApp(key: UniqueKey(), about: reported));
    await rest(t);
    await seen(t, find.text('Idag'));
    final phone = find.byIcon(Ic.menu).evaluate().isNotEmpty;

    // ---- an ingredient of one's own
    await food(t, Food.groceries);
    await tapText(t, 'Lägg till');
    await press(t, find.text('Skriv själv'));
    await type(t, 'Namn', 'havregryn');
    await type(t, 'kcal', '370');
    await type(t, '1 dl väger (g)', '35');
    await button(t, 'Spara');
    await seen(t, find.text('Havregryn'));

    // ---- a recipe with it: one line from the library, one that is only words
    await food(t, Food.recipes);
    await tapText(t, 'Lägg till');
    await press(t, find.text('Nytt recept'));
    await type(t, 'Namn', 'Gröt');
    await type(t, '4', '2');
    Future<void> line(String typed, String choice, String much) async {
      await tapText(t, 'Lägg till ingrediens');
      await type(t, 'Ingrediens', typed);
      await tapText(t, choice);
      await amount(t, much, unit: 'dl');
      await button(t, 'Lägg till');
    }

    await line('havre', 'Havregryn', '2');
    await line('vatten', 'Bara text: vatten', '4');
    // the amounts follow the portions once they are linked
    await write(
      t,

      await reach(
        t,
        find.byWidgetPredicate((w) => w is TextBox && w.minLines == 10),
      ),
      'Koka 2 dl havregryn i {vatten}.',
    );
    await rest(t);
    await tapText(t, 'Länka mängder');
    await seen(t, find.textContaining('Länkade 1 mängd.'));
    await tapText(t, 'Förhandsvisa');
    await reach(t, rich('Koka 2 dl havregryn i 4 dl vatten.'));
    await button(t, 'Spara');
    await reach(t, rich('Koka 2 dl havregryn i 4 dl vatten.'));
    // its ingredients are beside the method, or over it on the page
    await tapOn(t, find.byTooltip('Fler'));
    await reach(t, rich('Koka 3 dl havregryn i 6 dl vatten.'));
    // on a phone, past them, a button brings them up: the same ones
    if (phone) {
      final p = pageScroll()!;
      p.jumpTo(p.maxScrollExtent);
      await rest(t);
      final up = find.byKey(const ValueKey('aside'));
      if (up.evaluate().isNotEmpty) {
        await press(t, up);
        await press(t, find.byTooltip('Fler'));
        await close(t);
        await reach(t, rich('Koka 4 dl havregryn i 8 dl vatten.'));
        await tapOn(t, find.byTooltip('Färre'));
        await reach(t, rich('Koka 3 dl havregryn i 6 dl vatten.'));
      }
    }

    // ---- logged from its page: 2 dl × 35 g × 3,7 kcal / 2 = 130 kcal
    await tapText(t, 'Logga');
    await seen(t, find.text('130 kcal'));
    await press(t, find.text('Lunch'));
    await button(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal, 130);

    // ---- its ingredients on a new list
    await quiet(t);
    await tapText(t, 'Lägg i inköpslista');
    await write(
      t,

      find.descendant(
        of: find.byType(AddField),
        matching: find.byType(TextField),
      ),
      'Veckan',
    );
    await press(
      t,
      phone
          ? find.byTooltip('Lägg till')
          : find.widgetWithText(FilledButton, 'Lägg till'),
    );
    await seen(t, find.text('Ingredienserna ligger på Veckan'));
    await press(t, find.widgetWithText(OutlinedButton, 'Stäng'));
    final lists = await core.lists();
    expect(
      (lists.single.name, lists.single.left),
      ('Veckan', 1),
    ); // not the water

    // ---- saved in a new weekly menu, on Friday, for as many as shown
    await tapText(t, 'Spara');
    await tapText(t, 'Ny samling');
    await tapText(t, 'Planera på veckodagar');
    await button(t, 'Spara'); // named after the week by itself
    await press(t, find.text('fredag'));
    await close(t);
    await reach(t, find.text('Sparat'));
    await food(t, Food.plan);
    final menu = (await core.collections(today: dayNow())).single;
    await tapText(t, 'Hela ${menu.name.toLowerCase()}');
    Future<String> plan() async {
      final c = await core.collectionView(id: menu.id, today: dayNow());
      return [
        for (final d in c.days)
          for (final i in d.items) '${d.weekday} ${i.title} ${i.servings}',
      ].join(', ');
    }

    expect(await plan(), '5 Gröt 3.0');
    await tapOn(
      t,
      find.byWidgetPredicate(
        (w) =>
            w is Text &&
            (w.semanticsLabel ?? '').startsWith('Lägg till: fredag'),
      ),
    );
    await search(t, 'Hämtmat');
    await tapText(t, 'Lägg till som text');
    expect(await plan(), '5 Gröt 3.0, 5 Hämtmat 0.0');
    // dragged above the other one, by mouse or by press and hold
    await reach(t, find.text('Hämtmat'));
    final hold = await t.startGesture(t.getCenter(find.text('Hämtmat')));
    await t.pump(const Duration(milliseconds: 600));
    await hold.moveBy(const Offset(0, -20));
    await t.pump();
    await hold.moveTo(
      t.getTopLeft(
            find.ancestor(
              of: find.text('Gröt'),
              matching: find.byType(Movable<CollectionItemView>),
            ),
          ) +
          const Offset(80, 6),
    );
    await t.pump();
    await hold.up();
    await rest(t);
    expect(await plan(), '5 Hämtmat 0.0, 5 Gröt 3.0');
    // another day from its sheet; away and back
    await tapText(t, 'Hämtmat');
    await press(t, find.textContaining('tisdag '));
    expect(await plan(), '2 Hämtmat 0.0, 5 Gröt 3.0');
    await close(t);
    await tapOn(t, find.byTooltip('Ta bort: Hämtmat'));
    expect(await plan(), '5 Gröt 3.0');
    await press(t, find.text('Ångra'));
    expect(await plan(), '2 Hämtmat 0.0, 5 Gröt 3.0');
    // one more portion, on its row
    await quiet(t);
    await tapOn(t, find.byTooltip('Fler'));
    expect(await plan(), '2 Hämtmat 0.0, 5 Gröt 4.0');
    await tapOn(t, find.byTooltip('Färre'));
    // opens for as many as planned; all of it on the list
    await tapText(t, 'Gröt');
    await reach(t, rich('Koka 3 dl havregryn i 6 dl vatten.'));
    await t.binding.handlePopRoute();
    await rest(t);
    await tool(t, 'Till inköpslista');
    await press(t, find.widgetWithText(ChoiceRow, 'Veckan'));
    await press(t, find.widgetWithText(FilledButton, 'Visa listan'));
    final bought = await core.listView(id: lists.single.id);
    expect(bought.sections.single.items.single.amount, '6 dl');

    // ---- the list: ticked it stays in its place; written, it can be changed
    await tapText(t, 'Havregryn');
    var now = await core.listView(id: lists.single.id);
    expect((now.left, now.ticked, now.sections.length), (0, 1, 1));
    await write(
      t,

      find.descendant(
        of: find.byType(AddField),
        matching: find.byType(TextField),
      ),
      '2 servetter',
    );
    await t.testTextInput.receiveAction(TextInputAction.done);
    await rest(t);
    await tapText(t, 'Ändra');
    await amount(t, '3');
    await button(t, 'Spara');
    now = await core.listView(id: lists.single.id);
    expect(
      now.sections.expand((s) => s.items).map((i) => '${i.amount} ${i.name}'),
      containsAll(['6 dl Havregryn', '3 servetter']),
    );
    await tapText(t, 'Rensa bockade (1)');
    expect((await core.listView(id: lists.single.id)).ticked, 0);
    await back(t);
    await seen(t, find.text('Inköpslistor'));

    // ---- the day shows it; taking it away can be undone
    await section(t, Part.log);
    await tapText(t, 'Gröt');
    await tapText(t, 'Ta bort');
    expect((await core.dayView(day: dayNow())).kcal, 0);
    await press(t, find.text('Ångra'));
    expect((await core.dayView(day: dayNow())).kcal, 130);
    await quiet(t);

    // ---- more of an ingredient this time only: 2 dl eaten, not 1; and back again
    await tapText(t, 'Gröt');
    await tapText(t, 'Ändra ingredienser');
    await seen(t, find.text('1 dl · 35 g'));
    await tapText(t, 'Havregryn');
    await write(t, find.byKey(const ValueKey('amount')).last, '2');
    await button(t, 'Klar');
    await seen(t, find.text('2 dl · 70 g · ändrad'));
    // the ingredients are a step in the window: back to the amount, which says so
    await press(t, find.byTooltip('Tillbaka'));
    await seen(t, find.text('ändrat'));
    await seen(t, find.text('259 kcal'));
    await button(t, 'Spara');
    expect((await core.dayView(day: dayNow())).kcal, 259);
    await reach(t, find.textContaining('ändrad'));
    await tapText(t, 'Gröt');
    await tapText(t, 'Ändra ingredienser');
    await tapText(t, 'Som i receptet');
    await press(t, find.byTooltip('Tillbaka'));
    await button(t, 'Spara');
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
      await tapOn(t, find.byTooltip('Lägg till mellanmål'));
      await t.tap(find.byTooltip('Skanna streckkod').hitTestable().last);
      await settle(t);
      final digits = find.widgetWithText(TextField, 'Skriv siffrorna');
      await seen(t, digits);
      // the last one wrong: refused by the core, which must not take the app down
      await write(t, digits, '7310865004704');
      await t.tap(find.byTooltip('Sök').last);
      await settle(t);
      await seen(t, find.textContaining('Siffrorna stämmer inte'));
      // a slow computer may not have been ready for it: then once more
      for (var i = 0; i < 3 && digits.evaluate().isNotEmpty; i++) {
        trace('digits, time ${i + 1}');
        await write(t, digits, '7310865004703');
        await t.pump();
        await t.tap(find.byTooltip('Sök').last);
        await settle(t);
        await until(t, () => digits.evaluate().isEmpty, seconds: 5);
      }
    }

    await scan();
    expect(await until(t, () => asked.isNotEmpty), true);
    expect(asked.single, contains('openfoodfacts.org'));
    await seen(t, find.text('Axa Havregryn extra'));
    await reach(t, find.text('Är en sorts havregryn'));
    await button(t, 'Spara');
    await seen(t, find.text('540 kcal')); // a 150 g pack
    await button(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal, 130 + 540);
    await quiet(t);
    await scan();
    expect(asked.length, 1);
    await seen(t, find.text('540 kcal'));
    await button(t, 'Logga');
    await quiet(t);

    // ---- the calendar: another day and back
    final title = find.byKey(const ValueKey('calendar'));
    await tapOn(t, title);
    await seen(t, find.text('Loggat')); // no goal to judge by
    await press(t, find.byTooltip('Föregående månad'));
    final other = dayText(
      DateTime(DateTime.now().year, DateTime.now().month, 0),
    );
    await press(t, find.byKey(ValueKey(other)));
    expect(find.text('Idag'), findsNothing);
    await tapOn(t, title);
    await press(t, find.text('Idag'));
    await until(t, () => logDay.value == dayNow());

    // ---- the weight and the waist, from the same button; taken away and back
    await tapText(t, 'Logga');
    await press(t, find.text('Kropp').hitTestable());
    await type(t, 'Vikt (kg)', '80,5');
    await type(t, 'Midja (cm)', '88');
    await button(t, 'Spara');
    await reach(t, find.text('80,5 kg · midja 88'));
    await tapText(t, '80,5 kg · midja 88');
    await press(t, find.widgetWithText(OutlinedButton, 'Ta bort'));
    await until(t, () => find.text('80,5 kg · midja 88').evaluate().isEmpty);
    await press(t, find.text('Ångra'));
    await reach(t, find.text('80,5 kg · midja 88'));
    await quiet(t);

    // ---- Kropp: what is measured, another measurement to follow, and what it comes to
    Future<void> tab(String name) async {
      pageScroll()!.jumpTo(0);
      await rest(t);
      await press(
        t,
        find.descendant(of: find.byType(PageTabs), matching: rich(name)),
      );
    }

    await tab('Trender');
    await tapText(t, 'Kropp');
    await reach(t, find.text('88 cm'));
    await reach(t, find.text('Fyll i längd i Profil'));
    await tapText(t, 'Välj mått');
    await press(t, find.widgetWithText(CheckRow, 'Hals'));
    await close(t);
    await reach(t, find.text('Inte mätt än'));
    await tapOn(t, find.byTooltip('Om så mäter du'));
    await seen(
      t,
      find.textContaining('ungefär vid naveln', findRichText: true),
    );
    await close(t);
    await section(t, Part.profile);
    await tapText(t, 'Mål');
    // what one wants the body to be, and the way to what the rest is worked out from
    await type(t, 'Midja (cm)', '84');
    await tapText(t, 'Räkna ut åt mig');
    await tapText(t, 'Om dig →');
    await type(t, 'Längd (cm)', '180');
    await tapText(t, 'Man');
    // a phone's page has moved up while one wrote
    await tapOn(t, find.byType(BackLink));
    await until(
      t,
      () => find.textContaining('födelsedatum').evaluate().isNotEmpty,
    );
    await section(t, Part.log);
    await tab('Trender');
    await reach(t, find.textContaining('mål 84 cm'));
    await reach(t, find.text('0,49'));
    await reach(t, find.text('Bra'));
    await tapText(t, 'Midja');
    await press(t, find.textContaining('88 cm').hitTestable());
    await type(t, 'Hals (cm)', '38');
    await button(t, 'Spara');
    await close(t);
    await reach(t, find.text('ca 18 %'));
    await tab('Dag');

    // ---- a workout: words for two seconds, and two sets of an exercise there is
    await section(t, Part.training);
    await tool(t, 'Lägg till');
    await press(t, find.text('Nytt pass'));
    await type(t, 'Namn', 'Kort pass');
    // from the same search: only words, and an exercise with how it is done here
    await tapText(t, 'Lägg till övning');
    await type(t, 'Övning', 'Flow');
    await tapText(t, 'Bara text: Flow');
    await type(t, 'Hur länge?', '2 s');
    await button(t, 'Lägg till');
    await tapText(t, 'Lägg till övning');
    await type(t, 'Övning', 'räckhäv');
    await tapText(t, 'Pull-up');
    await tapOn(t, find.byTooltip('Färre'));
    await tapText(t, 'Tid');
    await seen(t, find.text('30–60 s'));
    await tapText(t, 'Reps');
    await tapText(t, '1–3');
    await button(t, 'Lägg till');
    await reach(t, find.text('2 × 1–3 · vila 3 min'));
    await press(t, find.byKey(const ValueKey('save')));
    await seen(t, find.text('ca 4 min'));
    await tool(t, 'Starta');
    await press(t, find.text('Starta klockan'));
    // it ends by itself, and the exercise comes
    await until(t, () => find.text('Set 1').evaluate().isNotEmpty);
    await press(t, find.byTooltip('Fler: reps'));
    // a weight comes and goes where it is
    await press(t, find.text('Vikt'));
    await press(t, find.byTooltip('Fler: kg'));
    await seen(t, rich('1 kg'));
    await press(t, find.byTooltip('Färre: kg'));
    await seen(t, find.text('Vikt'));
    await press(t, find.text('Vikt'));
    await press(t, rich('1 kg'));
    keyboard(t, up: true);
    await write(t, find.byKey(const ValueKey('amount')), '12,5');
    // what isn't needed makes room (a simulator may have its keyboard hidden)
    if (!Platform.isIOS && !Platform.isAndroid) {
      await until(t, () => find.text('Hela passet').evaluate().isEmpty);
      expect(find.text('Hela passet'), findsNothing);
    }
    await press(t, find.text('Kort pass'));
    keyboard(t, up: false);
    await seen(t, rich('12,5 kg'));
    await press(t, find.byTooltip('Ta bort vikten'));
    await seen(t, find.text('Vikt'));
    await press(t, find.text('Klart'));
    await seen(t, find.text('Vila'));
    // aside, and back by the bar under the pages
    await press(t, find.byTooltip('Lägg åt sidan'));
    await section(t, Part.log);
    await press(t, find.byKey(const ValueKey('training')));
    await press(t, find.text('Hoppa över'));
    // the set that is done: it was one more
    await press(t, find.text('2').last);
    await write(t, find.byKey(const ValueKey('amount')).first, '3');
    await button(t, 'Spara');
    // written, and done with the same tap
    await press(t, rich('1 reps'));
    keyboard(t, up: true);
    await write(t, find.byKey(const ValueKey('amount')), '2');
    await press(t, find.text('Klart'));
    keyboard(t, up: false);
    await seen(t, find.text('Hur kändes det?'));
    await press(t, find.text('Tungt'));
    await press(t, find.text('Spara i loggen'));
    await until(t, () => Trainer.instance.now == null);
    expect(Trainer.instance.now, null);
    final ups = await training.exercise(id: 'x/pull-up');
    expect((ups.ways.single.best, ups.times.single.text), ('3', '3, 2'));
    await tapText(t, 'Kort pass');
    await tapText(t, 'Pull-up');
    // the exercise alone: begun as it was done last, and thrown away
    await tapText(t, 'Om övningen');
    await reach(t, find.text('Bästa'));
    await tool(t, 'Starta');
    await seen(t, find.text('Hur många reps?'));
    await button(t, 'Starta');
    await seen(t, rich('Sikta på 1–3'));
    await seen(t, find.text('Set 2'));
    await press(t, find.byTooltip('Avsluta passet'));
    await press(t, find.text('Kasta'));
    await until(t, () => Trainer.instance.now == null);
    await rest(t);
    Frame.instance.navigator.currentState!.pop();
    await rest(t);
    // away and back, and something done without the app
    await more(t, 'Ta bort ur loggen');
    await press(t, find.text('Ångra'));
    await reach(t, find.text('Kort pass'));
    await tapOn(t, find.byTooltip('Logga träning'));
    await write(
      t,
      await reach(t, find.byKey(const ValueKey('amount')).first),
      '45',
    );
    final far = find.byType(DistanceRow);
    await reach(t, far);
    await write(t, find.descendant(of: far, matching: amountField), '3');
    await tapOn(
      t,
      find.descendant(of: far, matching: find.byType(DropdownButton<String?>)),
    );
    await press(t, find.text('m'));
    await seen(t, find.descendant(of: far, matching: find.text('3000')));
    await button(t, 'Logga');
    await reach(t, find.text('Promenad'));
    await reach(t, rich('3000 m'));
    // the week against the advice: the walk in minutes, two sets are not a day of strength
    pageScroll()!.jumpTo(0);
    await rest(t);
    await reach(t, find.text('45/150 min'));
    await reach(t, find.text('0/2 dagar'));
    await tapText(t, 'Puls');
    await seen(t, find.text('Din vecka'));
    await close(t);
    // a workout done without the phone: found by its name
    await reach(t, find.byTooltip('Logga träning'));
    await tapOn(t, find.byTooltip('Logga träning'));
    await tapText(t, 'Promenad');
    await press(t, find.text('Pass'));
    await write(t, find.byType(TextField).first, 'kort');
    await tapText(t, 'Kort pass');
    await button(t, 'Logga');
    await quiet(t);

    // ---- a workout given away and taken in again, beside the one there is
    final given = '${dir.path}/Kort pass.frisk';
    final short = (await training.trainingSearch(q: 'kort pass')).workouts;
    await training.shareWorkout(id: short.single.id, path: given);
    openFrisk(Frame.instance.navigator.currentContext!, given);
    await seen(t, find.text('Ett pass till dig'));
    await button(t, 'Lägg till bredvid mitt');
    await seen(t, find.text('ca 4 min'));
    Future<List<String>> order() async => [
      for (final g in await training.workouts())
        for (final w in g.rows) w.id,
    ];
    final was = await order();
    expect(was.length, 2);
    // the first past the second, with the keyboard
    await section(t, Part.training);
    final first = find.byKey(ValueKey(' ${was.first}'));
    await seen(t, first);
    Focus.of(
      t.element(find.descendant(of: first, matching: find.text('Kort pass'))),
    ).requestFocus();
    await rest(t);
    await t.sendKeyDownEvent(LogicalKeyboardKey.altLeft);
    await t.sendKeyEvent(LogicalKeyboardKey.arrowDown);
    await t.sendKeyUpEvent(LogicalKeyboardKey.altLeft);
    await rest(t);
    expect(await order(), was.reversed);
    // ---- how long to rest: also after so long, and however far
    await more(t, 'Vila mellan set');
    final minute = find.ancestor(
      of: find.text('30–60 s'),
      matching: find.byType(Row),
    );
    await press(
      t,
      find.descendant(of: minute.first, matching: find.byTooltip('Fler')),
    );
    await seen(
      t,
      find.descendant(of: minute.first, matching: find.text('1:15')),
    );
    await seen(t, find.text('Oavsett hur långt'));
    await close(t);
    expect((await training.restTable())[7].seconds, 75);

    // ---- only a clock: rounds until one stops, which then says how many
    await more(t, 'Bara en klocka');
    // below one there is no end, and nothing is below that
    final rounds = find.ancestor(
      of: find.text('Varv'),
      matching: find.byType(Column),
    );
    Finder step(String way) =>
        find.descendant(of: rounds.first, matching: find.byTooltip('$way: '));
    for (var i = 0; i < 9; i++) {
      await press(t, step('Färre'));
    }
    await seen(t, rich('∞'));
    await press(t, step('Fler'));
    await seen(t, rich('1'));
    await press(t, step('Färre'));
    await seen(t, rich('∞'));
    await button(t, 'Starta');
    await press(t, find.text('Starta nu'));
    await seen(t, find.text('Varv 1'));
    await press(t, find.text('Klart'));
    await seen(t, find.textContaining('varv 2'));
    await press(t, find.byTooltip('Avsluta passet'));
    await until(t, () => Trainer.instance.now == null);
    await seen(t, find.text('1 varv klart'));
    // stopped from a locked phone, when it is held: its page goes too
    await more(t, 'Bara en klocka');
    await button(t, 'Starta');
    final ending = find.byTooltip('Avsluta passet');
    await seen(t, ending);
    await Trainer.instance.tapped('stop', 0);
    expect(Trainer.instance.now, isNotNull);
    await Trainer.instance.tapped('pause', 0);
    await Trainer.instance.tapped('stop', 0);
    expect(Trainer.instance.now, null);
    expect(await until(t, () => ending.evaluate().isEmpty), true);

    // ---- a reminder after as many days as one likes; only a phone gives it
    openReminder(Frame.instance.navigator.currentContext!);
    await tapText(t, 'Påminn mig');
    final days = find.byKey(const ValueKey('amount')).first;
    final time = find.descendant(
      of: find.byKey(const ValueKey('time')),
      matching: find.byKey(const ValueKey('amount')),
    );
    await write(t, days, '45');
    await until(
      t,
      () => find.textContaining('säger den till').evaluate().isNotEmpty,
    );
    await write(t, days, '400');
    await seen(t, find.text('Mellan 1 och 365 dagar'));
    expect((await Reminder.kept())?.days, 45);
    // at what time one likes
    await write(t, days, '45');
    await write(t, time, '25');
    await seen(t, find.text('En tid på dygnet, som 17:00'));
    await write(t, time, '18.45');
    await seen(t, find.textContaining('klockan 18:45'));
    await press(
      t,
      find.descendant(
        of: find.byKey(const ValueKey('time')),
        matching: find.byTooltip('Fler'),
      ),
    );
    await seen(t, find.textContaining('klockan 19:00'));
    expect((await Reminder.kept())?.time, 19 * 60);
    await tapText(t, 'Påminn mig');
    await until(t, () => find.byType(AmountRow).evaluate().isEmpty);
    await close(t);
    expect(await Reminder.kept(), null);
    await section(t, Part.log);
    await quiet(t);

    // ---- the trends, from the same entries, as a chart or a table
    await tapText(t, 'Trender');
    // the days last picked are remembered, also from the size before
    await tapText(t, '7 dagar');
    final trendsOf = find.byType(Segmented<TrendsOf>);
    await press(
      t,
      find.descendant(of: trendsOf, matching: find.text('Träning')),
    );
    await reach(t, find.text('3 gånger'));
    await reach(t, find.text('Muskler'));
    pageScroll()!.jumpTo(0);
    await rest(t);
    await press(t, find.descendant(of: trendsOf, matching: find.text('Mat')));
    await reach(t, find.text('1 av 7 dagar loggade'));
    await reach(t, find.text('${n0(1210)} kcal'));
    final energy = find.byWidgetPredicate(
      (w) => w is TrendChart && w.name == 'Energi',
    );
    Future<void> showEnergy(String how) async {
      await tapOn(
        t,
        find.descendant(of: energy, matching: find.byIcon(Ic.more)),
      );
      await press(t, find.text(how));
    }

    for (final how in ['Snitt', 'Linje', 'Staplar', 'Tabell']) {
      await showEnergy(how);
    }
    await reach(t, find.text(n0(1210)));
    expect(await core.choice(key: 'chart_energy'), 'table');
    await reach(
      t,
      find.textContaining('Axa Havregryn extra', findRichText: true),
    );
    await tapOn(t, find.widgetWithText(FilterChip, 'Protein'));
    pageScroll()!.jumpTo(0);
    await rest(t);
    await tapText(t, 'Ett år');
    await reach(t, find.text('Varje stapel är en vecka.'));
    pageScroll()!.jumpTo(0);
    await rest(t);
    await press(
      t,
      find.descendant(of: find.byType(PageTabs), matching: rich('Dag')),
    );

    // ---- the recipe with the product just added, a kind of its oats: 252 / 2
    await food(t, Food.recipes);
    await tapText(t, 'Gröt');
    await tapOn(t, find.byTooltip('Välj sort: havregryn'));
    await tapOn(t, rich('Axa Havregryn extra'));
    if (find.byTooltip('Stäng').hitTestable().evaluate().isNotEmpty) {
      await close(t);
    }
    if (find.byTooltip('Stäng').hitTestable().evaluate().isNotEmpty) {
      await close(t);
    }
    await tapText(t, 'Logga');
    await seen(t, find.text('126 kcal'));
    await button(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal, 1210 + 126);
    await quiet(t);

    // ---- two photos of it: read upright, turned, cropped, the second one first
    photos.pickPhotos = ({required camera}) async => [
      base64Decode(_photo),
      Uint8List.fromList([1, 2, 3]), // not a photo: said, and the rest kept
    ];
    Future<void> addPhoto() async {
      await tapOn(t, find.bySemanticsLabel('Lägg till bild'));
      if (Platform.isIOS || Platform.isAndroid) await tapText(t, 'Välj bilder');
      await settle(t);
    }

    Future<List<PhotoView>> saved() async {
      await quiet(t);
      await button(t, 'Spara');
      final id = (await core.recipes(q: 'gröt')).single.id;
      return (await core.recipe(id: id)).photos;
    }

    Finder ofPhotos(String text) => find.descendant(
      of: find.byType(PhotosField),
      matching: find.text(text),
    );
    await tool(t, 'Redigera');
    await addPhoto();
    await seen(t, find.text('Bilden går inte att läsa.'));
    await quiet(t);
    await addPhoto();
    await quiet(t);
    await tapOn(t, ofPhotos('Redigera'));
    await settle(t);
    await press(t, find.byTooltip('Vrid åt höger'));
    await press(t, find.text('1:1'));
    await press(t, find.text('Fritt'));
    await t.drag(
      find.byKey(const ValueKey(Grip.topLeft)),
      const Offset(60, 40),
    );
    await rest(t);
    await press(t, find.text('Klar'));
    await tapOn(t, ofPhotos('Gör till omslag'));
    var shown = await saved();
    expect([for (final p in shown) p.quarterTurns], [1, 0]);
    expect(shown.first.crop!.w, lessThan(0.5));
    expect(shown.last.crop, null);
    final file0 = await decodeImageFromList(
      File(shown.last.path).readAsBytesSync(),
    );
    expect((file0.width, file0.height), (32, 64)); // it lay down in the file
    await tool(t, 'Redigera');
    await reach(t, ofPhotos('Ta bort'));
    await t.tap(ofPhotos('Ta bort').first);
    await rest(t);
    shown = await saved();
    expect([for (final p in shown) p.quarterTurns], [0]);

    // ---- eating out: a dish made while logging, from 2 dl of the oats (259 kcal)
    // and what a restaurant adds (120)
    await section(t, Part.log);
    await tapOn(t, find.byTooltip('Lägg till lunch'));
    await tapText(t, 'Ute');
    await tapText(t, 'Ny rätt');
    await type(t, 'Ställe', 'Caféet');
    await type(t, 'Rätt', 'Grötfrukost');
    await tapText(t, 'Räknat på ingredienser');
    await tapText(t, 'Lägg till ingrediens');
    await search(t, 'havregryn');
    await tapText(t, 'Havregryn');
    await amount(t, '2', unit: 'dl');
    await button(t, 'Lägg till');
    await reach(t, find.text('379 kcal/portion'));
    await button(t, 'Spara');
    await seen(t, find.text('379 kcal'));
    await button(t, 'Logga');
    expect((await core.dayView(day: dayNow())).kcal.round(), 1210 + 126 + 379);
    // its page: the number from the place instead; away and back
    await food(t, Food.out);
    await seen(t, find.widgetWithText(FoodTile, 'Grötfrukost')); // had by me
    await tapOn(t, find.widgetWithText(Fold, 'Caféet'));
    await press(t, find.widgetWithText(FoodTile, 'Grötfrukost'));
    await reach(t, find.text('2 dl'));
    await tool(t, 'Redigera');
    await tapText(t, 'Från stället');
    await type(t, 'kcal', '400');
    await button(t, 'Spara');
    await seen(t, find.text('Från stället'));
    await reach(t, rich('400 kcal per portion'));
    await more(t, 'Ta bort rätten');
    await seen(t, find.text('Inga rätter än'));
    await press(t, find.text('Ångra'));
    await seen(t, find.widgetWithText(FoodTile, 'Grötfrukost'));

    // ---- Balans: a target of one's own; a bar opened, with its advice; the dice
    await section(t, Part.profile);
    await tapText(t, 'Så räknar du');
    await tapText(t, 'Balans');
    await tapText(t, 'Balansmål');
    final fish = await reach(t, find.byKey(const ValueKey('target fish')));
    await write(
      t,

      find.descendant(of: fish, matching: find.byType(TextField)),
      '3',
    );
    FocusManager.instance.primaryFocus?.unfocus();
    await rest(t);
    await back(t);
    await reach(t, find.text('1 eget'));
    await section(t, Part.log);
    await tapText(t, 'Mer av');
    await tapText(t, 'Fisk');
    await seen(t, find.text('0 av 3 dagar i veckan'));
    await seen(t, find.text('Varför?'));
    await press(t, find.byTooltip('Tillbaka'));
    await press(t, find.text('Näring').hitTestable());
    await tapText(t, 'Alla näringsvärden');
    await reach(t, find.text('Kolhydrater'));
    await press(t, find.byTooltip('Tillbaka'));
    await close(t);
    await tapOn(t, find.byTooltip('Om Balans'));
    await tapText(t, 'Kostråd →');
    await reach(t, find.textContaining('minst 500 gram om dagen'));
    await back(t);
    // porridge is no dinner: nothing to suggest, so any recipe; and another one
    await food(t, Food.recipes);
    await more(t, 'Föreslå ett recept');
    await tapText(t, 'En annan');
    await seen(t, find.text('Slumpad'));
    await seen(t, find.text('Lägg i inköpslista'));

    // ---- one search over all of it; then only one kind; and a filter
    await food(t, Food.plan);
    await lookFor(t, 'gröt');
    await seen(t, find.widgetWithText(FoodTile, 'Gröt'));
    await seen(t, find.widgetWithText(FoodTile, 'Grötfrukost'));
    await press(
      t,
      find.descendant(of: find.byType(PageTabs), matching: rich('Ute 1')),
    );
    expect(find.widgetWithText(FoodTile, 'Gröt'), findsNothing);
    await lookFor(t, 'havre');
    await seen(t, find.widgetWithText(FoodTile, 'Axa Havregryn extra'));
    await food(t, Food.plan);
    await tapText(t, 'Sparade recept');
    await chip(t, 'Sparade');
    await tool(t, 'Filtrera');
    await tapOn(t, find.widgetWithText(Fold, 'Ingredienser'));
    await search(t, 'havre');
    await press(t, find.text('Havregryn').hitTestable());
    await press(t, find.text('Visa 1 recept'));
    await chip(t, 'Havregryn');
    await tapText(t, 'Rensa filter');
    await until(
      t,
      () => find.widgetWithText(InputChip, 'Sparade').evaluate().isEmpty,
    );

    // ---- a tool, made while editing the recipe that needs it
    await tapText(t, 'Gröt');
    await tool(t, 'Redigera');
    await type(t, 'Lägg till redskap …', 'kastrull');
    await tapOn(
      t,
      find.descendant(
        of: find.byType(ToolsField),
        matching: find.text('Lägg till'),
      ),
    );
    await reach(t, find.text('Kastrull'));
    await type(t, '1', '2');
    await button(t, 'Spara');
    await tapOn(t, find.textContaining('Kastrull'));
    await seen(t, find.bySemanticsLabel('Köksredskap'));
    await reach(t, find.text('Gröt'));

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
      await rest(t);
    }

    await opened();
    await press(t, find.text('Visa receptet'));
    await seen(t, find.text('Lägg i inköpslista'));
    await food(t, Food.recipes);
    await core.takeAway(kind: 'recipe', id: porridge);
    await opened();
    await press(t, find.text('Lägg till i mina recept'));
    await seen(t, find.text('Lägg i inköpslista'));
    expect((await core.recipes(q: 'gröt')).single.id, porridge);
    // taken away at once from its page, and back
    await more(t, 'Ta bort receptet');
    await until(t, () => find.text('Ångra').evaluate().isNotEmpty);
    expect(await core.recipes(q: 'gröt'), isEmpty);
    await press(t, find.text('Ångra'));
    expect((await core.recipes(q: 'gröt')).single.id, porridge);

    // ---- the oats: Livsmedelsverket's values, a duplicate, and something made of them
    Future<void> newOne(String name) async {
      await food(t, Food.groceries);
      await tapText(t, 'Lägg till');
      await press(t, find.text('Skriv själv'));
      await type(t, 'Namn', name);
      await button(t, 'Spara');
      await seen(t, find.text('Näringsvärden saknas.'));
      await rest(t);
    }

    await food(t, Food.groceries);
    await press(t, find.widgetWithText(FoodTile, 'Havregryn')); // one of mine
    await tool(t, 'Redigera');
    await tapText(t, 'Värden från Livsmedelsverket');
    await press(t, find.textContaining('kcal/100 g').first);
    await seen(t, find.text('Från Livsmedelsverket'));
    await button(t, 'Spara');
    await seen(t, find.textContaining('Från Livsmedelsverket: Havre'));
    await newOne('Havre');
    await more(t, 'Slå ihop med …');
    await search(t, 'havregryn');
    await press(t, find.widgetWithText(Hit, 'Havregryn'));
    await seen(t, find.text('Slå ihop havre med havregryn?'));
    await press(t, find.widgetWithText(FilledButton, 'Slå ihop'));
    await seen(t, find.textContaining('Från Livsmedelsverket: Havre'));
    expect(
      (await core.library_(q: 'havre')).map((g) => g.name),
      isNot(contains('Havre')),
    );
    await newOne('Müsli');
    await tool(t, 'Redigera');
    await tapText(t, 'Räkna på ingredienser');
    await tapText(t, 'Lägg till ingrediens');
    await search(t, 'havregryn');
    await press(t, find.widgetWithText(Hit, 'Havregryn'));
    await button(t, 'Lägg till');
    await reach(t, find.textContaining('Ingredienserna väger'));
    await button(t, 'Spara');
    await seen(t, find.text('Räknat på ingredienser'));
    await more(t, 'Ta bort ingrediensen');
    await seen(t, find.text('Ångra'));
    expect(await core.library_(q: 'müsli'), isEmpty);
    await quiet(t);

    // ---- sorted by what is in it
    await food(t, Food.groceries);
    await tool(t, 'Filtrera');
    await press(t, find.widgetWithText(FilterChip, 'Protein'));
    await press(t, find.text('Per 100 kcal'));
    await button(t, 'Visa');
    await chip(t, 'Mest protein');
    await reach(t, find.text('Axa Havregryn extra'));

    // ---- the day's copy, and back to it after something went wrong
    final eaten = (await core.dayView(day: dayNow())).kcal;
    await copies.makeCopy();
    expect(copies.copyProblem.value, null);
    final (dish, spot) = (
      (await core.recipes(q: 'gröt')).single.id,
      (await core.out(q: '')).places.single.id,
    );
    await core.takeAway(kind: 'recipe', id: dish);
    await core.takeAway(kind: 'place', id: spot);
    await section(t, Part.profile);
    await tapText(t, 'Kopior och filer');
    await reach(t, find.text('Senaste kopian: idag'));
    await tapText(t, 'Gå tillbaka till en kopia');
    await press(t, find.text('Idag'));
    await press(t, find.widgetWithText(FilledButton, 'Gå tillbaka'));
    final again = (await core.recipes(q: 'gröt')).single;
    expect(again.photo, isNotNull);
    expect((await core.out(q: '')).places.single.dishes, 1);
    expect((await core.dayView(day: dayNow())).kcal, eaten);

    // ---- through a folder: here it is this device alone, but all of it is there
    await quiet(t);
    await back(t);
    await tapText(t, 'Enheter och personer');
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
    await button(t, 'Spara');
    await until(
      t,
      // below the edge of a low window
      () =>
          find.text('Kopiera koden', skipOffstage: false).evaluate().isNotEmpty,
      seconds: 60,
    );
    await reach(t, find.text('Kopiera koden'));
    await close(t);
    expect((await net.peers()).view.myName, 'Kim');
    final code = (await net.invite(own: true, name: 'Test')).code;
    expect((await net.lookAtInvitation(code: code)).own, true);
    await expectLater(
      net.acceptInvitation(code: code, name: 'Test'),
      throwsA(predicate((e) => '$e'.contains('oneself'))),
    );
    await section(t, Part.profile);
    await reach(t, find.text('Kim')); // the name is mine now
    await food(t, Food.plan);
    await tapText(t, 'Veckan');
    await tool(t, 'Namn och delning');
    await reach(t, find.text('Anslut först den du vill dela med.'));
    await close(t);

    // ---- in English, and back
    await section(t, Part.profile);
    await tapText(t, 'Språk');
    await press(t, find.text('English'));
    await seen(t, find.text('Language'));
    await section(t, Part.food);
    await seen(t, find.text('Eating out'));
    expect((await core.categories()).first.name, isNot('Pasta, ris och gryn'));
    await section(t, Part.profile);
    await tapText(t, 'Language');
    await press(t, find.text('Svenska'));
    await seen(t, find.text('Språk'));

    // ---- everything in one file, and back
    final file = '${dir.path}/kopia.frisk';
    await core.writeBackup(path: file);
    final r = await core.mergeBackup(path: file);
    expect(r.changes, 0); // all of it is here already
  }

  // an ingredient, a recipe, the log, a list; FRISK_SIZE runs one of the sizes alone:
  // desk (the window as it opens), phone, or small (as low as the window on a Mac,
  // which the others are not: to try here what failed there)
  final only = Platform.environment['FRISK_SIZE'];
  void sized(String name, Size size) => testWidgets(name, (t) async {
    t.view
      ..devicePixelRatio = 1
      ..physicalSize = size;
    addTearDown(t.view.reset);
    await told(() => aDay(t));
  });
  if (only == null || only == 'desk') {
    testWidgets('a day with the app', (t) => told(() => aDay(t)));
  }
  if (only == 'small') {
    sized('a day with the app, in a small window', const Size(800, 600));
  }
  if (!Platform.isIOS &&
      !Platform.isAndroid &&
      (only == null || only == 'phone')) {
    sized('a day with the app, the size of a phone', const Size(375, 667));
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
