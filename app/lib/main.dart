import 'package:material_ui/material_ui.dart';

import 'src/rust/api/about.dart';
import 'src/rust/frb_generated.dart';
import 'src/ui/home_page.dart';
import 'src/ui/theme.dart';

Future<void> main() async {
  await RustLib.init();
  runApp(FriskApp(about: await about()));
}

class FriskApp extends StatelessWidget {
  const FriskApp({super.key, required this.about});

  /// What the Rust core reported at start.
  final About about;

  @override
  Widget build(BuildContext context) {
    return MaterialApp(
      title: 'Frisk',
      theme: friskTheme(Brightness.light),
      darkTheme: friskTheme(Brightness.dark),
      home: HomePage(about: about),
    );
  }
}
