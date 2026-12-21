import 'package:flutter_test/flutter_test.dart';

import 'package:frisk/main.dart';
import 'package:frisk/src/rust/api/about.dart';

void main() {
  testWidgets('the first screen shows what the core reported', (tester) async {
    await tester.pumpWidget(
      const FriskApp(
        about: About(coreVersion: '0.1.0', sqliteVersion: '3.50.0'),
      ),
    );

    expect(find.text('Frisk'), findsOneWidget);
    expect(find.text('Hej från Rust!'), findsOneWidget);
    expect(find.text('Kärnan 0.1.0 · SQLite 3.50.0'), findsOneWidget);
  });
}
