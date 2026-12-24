import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/src/recipes/recipe_card.dart';
import 'package:frisk/src/recipes/recipes_page.dart';
import 'package:frisk/src/rust/frb_generated.dart';
import 'package:frisk/src/rust/third_party/frisk_core/app/view.dart';
import 'package:frisk/src/ui/widgets.dart';
import 'package:material_ui/material_ui.dart';

/// A core that takes its time. What it isn't asked about here is never answered.
class _SlowCore implements RustLibApi {
  static const wait = Duration(milliseconds: 400);

  static final cards = [
    for (var i = 0; i < 40; i++)
      RecipeCard(
        id: '$i',
        title: 'Recept $i',
        tags: const [],
        colors: const [],
        treat: false,
        grade: '',
        saved: true,
      ),
  ];

  @override
  Future<Browse> crateApiAppBrowse({required RecipeFilters filters}) =>
      Future.delayed(
        wait,
        () => Browse(
          cards: cards,
          tags: const [],
          hints: const [],
          ingredients: const [],
          home: filters.collection != null
              ? null
              : Home(
                  bubbles: const [],
                  shelves: [
                    for (final kind in ['new', 'quick', 'top', 'saved'])
                      Shelf(kind: kind, cards: cards.take(6).toList()),
                  ],
                ),
        ),
      );

  @override
  SortChoices crateApiAppSortChoices() =>
      const SortChoices(most: [], least: []);

  @override
  dynamic noSuchMethod(Invocation i) => Completer<Never>().future;
}

void main() {
  setUpAll(() => RustLib.initMock(api: _SlowCore()));

  for (final (name, size) in [
    ('a phone', const Size(390, 844)),
    ('a computer', const Size(1280, 720)),
  ]) {
    testWidgets('"Visa alla" goes to the first of them, on $name', (t) async {
      t.view
        ..devicePixelRatio = 1
        ..physicalSize = size;
      addTearDown(t.view.reset);
      await t.pumpWidget(
        MaterialApp(
          theme: friskTheme(Brightness.light),
          localizationsDelegates: [
            L10n.delegate,
            ...GlobalMaterialLocalizations.delegates,
          ],
          locale: const Locale('sv'),
          supportedLocales: L10n.supportedLocales,
          home: const Scaffold(body: RecipesPage()),
        ),
      );
      await t.pump(_SlowCore.wait);
      await t.pumpAndSettle();
      // the last row, far down the page
      final all = find.text('Visa alla →', skipOffstage: false);
      await t.ensureVisible(all.last);
      await t.pumpAndSettle();
      await t.tap(all.hitTestable().last);
      await t.pump(); // asked, not yet answered
      await t.pump(_SlowCore.wait);
      await t.pumpAndSettle();
      final first = find.widgetWithText(RecipeTile, 'Recept 0');
      expect(first.hitTestable(), findsOneWidget);
      expect(t.getTopLeft(first).dy, inInclusiveRange(0, size.height * 0.75));
    });
  }
}
