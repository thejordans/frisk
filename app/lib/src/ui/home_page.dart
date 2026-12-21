import 'package:material_ui/material_ui.dart';

import '../rust/api/about.dart';

/// The first screen for now (phase 0): proves that the Rust core runs on this
/// device by showing what it reported.
class HomePage extends StatelessWidget {
  const HomePage({super.key, required this.about});

  final About about;

  @override
  Widget build(BuildContext context) {
    final text = Theme.of(context).textTheme;
    return Scaffold(
      body: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text('Frisk', style: text.displayMedium),
            const SizedBox(height: 8),
            Text('Hej från Rust!', style: text.titleLarge),
            const SizedBox(height: 16),
            Text('Kärnan ${about.coreVersion} · SQLite ${about.sqliteVersion}'),
          ],
        ),
      ),
    );
  }
}
