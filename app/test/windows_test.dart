import 'package:flutter_test/flutter_test.dart';
import 'package:frisk/src/ui/widgets.dart';
import 'package:material_ui/material_ui.dart';

/// A page with a button that opens a window; in it a field, and a way to pick something in
/// a window of its own.
class _Page extends StatelessWidget {
  const _Page(this.got);

  /// What came of the first window, and of the second.
  final List<Object?> got;

  @override
  Widget build(BuildContext context) => Scaffold(
    body: Center(
      child: TextButton(
        onPressed: () async => got.add(
          await showAppSheet<String>(
            context,
            (context) => Column(
              children: [
                const TextField(),
                TextButton(
                  onPressed: () async => got.add(
                    await showAppSheet<int>(
                      context,
                      (context) => TextButton(
                        onPressed: () => Navigator.pop(context, 7),
                        child: const Text('Sju'),
                      ),
                      title: 'Välj',
                    ),
                  ),
                  child: const Text('Välj en'),
                ),
                TextButton(
                  onPressed: () => Navigator.pop(context, 'klar'),
                  child: const Text('Klar'),
                ),
              ],
            ),
            title: 'Först',
          ),
        ),
        child: const Text('Öppna'),
      ),
    ),
  );
}

void main() {
  for (final (name, size) in [
    ('a phone', const Size(390, 844)),
    ('a computer', const Size(1280, 720)),
  ]) {
    Future<List<Object?>> open(WidgetTester t) async {
      t.view
        ..devicePixelRatio = 1
        ..physicalSize = size;
      addTearDown(t.view.reset);
      final got = <Object?>[];
      await t.pumpWidget(
        MaterialApp(
          theme: friskTheme(Brightness.light),
          localizationsDelegates: [
            L10n.delegate,
            ...GlobalMaterialLocalizations.delegates,
          ],
          locale: const Locale('sv'),
          supportedLocales: L10n.supportedLocales,
          home: _Page(got),
        ),
      );
      await t.tap(find.text('Öppna'));
      await t.pumpAndSettle();
      await t.enterText(find.byType(TextField), 'skrivet');
      await t.tap(find.text('Välj en'));
      await t.pumpAndSettle();
      return got;
    }

    testWidgets('a window from a window is a step in it, on $name', (t) async {
      final got = await open(t);
      // one window: the first is not under it, and there is an arrow and no cross
      expect(
        find.byType(ModalBarrier),
        findsNWidgets(2),
      ); // the page's, and one
      expect(find.text('Välj'), findsOneWidget);
      expect(find.text('Först'), findsNothing);
      expect(find.byTooltip('Stäng'), findsNothing);
      await t.tap(find.text('Sju'));
      await t.pumpAndSettle();
      expect(got, [7]);
      // what was written is still there
      expect(find.text('Först'), findsOneWidget);
      expect(find.text('skrivet'), findsOneWidget);
      await t.tap(find.text('Klar'));
      await t.pumpAndSettle();
      expect(got, [7, 'klar']);
      expect(find.text('Först'), findsNothing);
    });

    testWidgets('back goes one step, on $name', (t) async {
      final got = await open(t);
      await t.tap(find.byTooltip('Tillbaka'));
      await t.pumpAndSettle();
      expect(got, [null]);
      expect(find.text('Först'), findsOneWidget);
      // the same with the device's own way back
      await t.tap(find.text('Välj en'));
      await t.pumpAndSettle();
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(got, [null, null]);
      expect(find.text('skrivet'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(got, [null, null, null]);
      expect(find.text('Först'), findsNothing);
    });
  }

  testWidgets('dragged down, a window goes with all its steps', (t) async {
    t.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(390, 844);
    addTearDown(t.view.reset);
    final got = <Object?>[];
    await t.pumpWidget(
      MaterialApp(
        theme: friskTheme(Brightness.light),
        localizationsDelegates: [
          L10n.delegate,
          ...GlobalMaterialLocalizations.delegates,
        ],
        locale: const Locale('sv'),
        supportedLocales: L10n.supportedLocales,
        home: _Page(got),
      ),
    );
    await t.tap(find.text('Öppna'));
    await t.pumpAndSettle();
    await t.tap(find.text('Välj en'));
    await t.pumpAndSettle();
    await t.fling(find.text('Välj'), const Offset(0, 400), 2000);
    await t.pumpAndSettle();
    expect(find.text('Välj'), findsNothing);
    expect(find.text('Först'), findsNothing);
    expect(got, unorderedEquals([null, null]));
    // and it opens again
    await t.tap(find.text('Öppna'));
    await t.pumpAndSettle();
    expect(find.text('Först'), findsOneWidget);
  });

  testWidgets('a small menu does what is chosen, and nothing when left', (
    t,
  ) async {
    final done = <String>[];
    await t.pumpWidget(
      MaterialApp(
        theme: friskTheme(Brightness.light),
        home: Scaffold(
          body: Align(
            alignment: Alignment.bottomRight,
            child: Builder(
              builder: (button) => IconButton(
                icon: const Icon(Ic.more),
                onPressed: () => openCmds(button, [
                  Cmd(Ic.edit, 'Ändra', () => done.add('ändrad')),
                  Cmd(
                    Ic.trash,
                    'Ta bort',
                    () => done.add('borta'),
                    danger: true,
                  ),
                ]),
              ),
            ),
          ),
        ),
      ),
    );
    await t.tap(find.byIcon(Ic.more));
    await t.pumpAndSettle();
    // over the button, not on it
    expect(
      t.getBottomLeft(find.text('Ta bort')).dy,
      lessThan(t.getTopLeft(find.byType(IconButton)).dy),
    );
    await t.tapAt(const Offset(10, 10));
    await t.pumpAndSettle();
    expect(done, isEmpty);
    await t.tap(find.byIcon(Ic.more));
    await t.pumpAndSettle();
    await t.tap(find.text('Ta bort'));
    await t.pumpAndSettle();
    expect(done, ['borta']);
  });
}
