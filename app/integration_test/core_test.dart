import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';

import 'package:frisk/main.dart';
import 'package:frisk/src/rust/api/about.dart';
import 'package:frisk/src/rust/frb_generated.dart';

/// Runs on a real device or desktop with the real Rust library:
/// `flutter test integration_test` (on Linux CI under xvfb).
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  setUpAll(() async => await RustLib.init());

  testWidgets('the Rust core answers', (tester) async {
    final reported = await about();
    expect(reported.sqliteVersion, startsWith('3.'));

    await tester.pumpWidget(FriskApp(about: reported));
    expect(find.text('Hej från Rust!'), findsOneWidget);
  });
}
