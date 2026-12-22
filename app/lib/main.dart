import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'src/rust/api/about.dart';
import 'src/rust/api/app.dart' as core;
import 'src/rust/frb_generated.dart';
import 'src/shell.dart';
import 'src/ui/widgets.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  LicenseRegistry.addLicense(() async* {
    yield LicenseEntryWithLineBreaks([
      'Figtree',
    ], await rootBundle.loadString('assets/fonts/OFL.txt'));
  });
  await initializeDateFormatting('sv');
  await RustLib.init();
  About? started;
  try {
    // FRISK_DIR: another folder for the data, for trying things out on a computer
    final dir =
        Platform.environment['FRISK_DIR'] ??
        (await getApplicationSupportDirectory()).path;
    await core.openApp(dir: dir);
    started = await about();
  } catch (e, st) {
    FlutterError.reportError(FlutterErrorDetails(exception: e, stack: st));
  }
  runApp(FriskApp(about: started));
}

class FriskApp extends StatelessWidget {
  const FriskApp({super.key, required this.about});

  /// What the core reported at start; null when the database couldn't be opened.
  final About? about;

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'Frisk',
    debugShowCheckedModeBanner: false,
    theme: friskTheme(Brightness.light),
    darkTheme: friskTheme(Brightness.dark),
    localizationsDelegates: [
      L10n.delegate,
      ...GlobalMaterialLocalizations.delegates,
    ],
    supportedLocales: L10n.supportedLocales,
    home: about == null
        ? Builder(
            builder: (context) => Scaffold(
              body: Center(
                child: Empty(
                  icon: Icons.error_outline,
                  title: context.l10n.startFailed,
                ),
              ),
            ),
          )
        : Shell(about: about!),
  );
}
