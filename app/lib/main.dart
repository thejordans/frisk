import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:intl/date_symbol_data_local.dart';
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'src/files/incoming.dart';
import 'src/language.dart';
import 'src/profile/copies.dart';
import 'src/rust/api/about.dart';
import 'src/rust/api/app.dart' as core;
import 'src/rust/frb_generated.dart';
import 'src/shell.dart';
import 'src/rust/api/peers.dart' as net;
import 'src/sync/peers.dart';
import 'src/sync/sync.dart';
import 'src/training/reminder.dart';
import 'src/training/trainer.dart';
import 'src/ui/widgets.dart';

/// Kept for as long as the app runs.
// ignore: unused_element
AppLifecycleListener? _life;

Future<void> main(List<String> args) async {
  WidgetsFlutterBinding.ensureInitialized();
  LicenseRegistry.addLicense(() async* {
    yield LicenseEntryWithLineBreaks([
      'Figtree',
    ], await rootBundle.loadString('assets/fonts/OFL.txt'));
  });
  await initializeDateFormatting();
  await RustLib.init();
  Language.apply();
  About? started;
  try {
    // FRISK_DIR: another folder for the data, for trying things out on a computer
    final dir =
        Platform.environment['FRISK_DIR'] ??
        (await getApplicationSupportDirectory()).path;
    await core.openApp(dir: dir);
    await Language.read();
    await Look.read();
    started = await about();
  } catch (e, st) {
    FlutterError.reportError(FlutterErrorDetails(exception: e, stack: st));
  }
  openedAtStart = args.where((a) => a.endsWith('.frisk')).firstOrNull;
  runApp(FriskApp(about: started));
  if (started != null) {
    // after the first screen is there; and each time the app comes back
    Future.delayed(const Duration(seconds: 3), makeCopy);
    Syncing.instance.begin();
    Peers.instance.begin();
    Trainer.instance.begin();
    Reminder.plan();
    _life = AppLifecycleListener(
      onResume: () {
        makeCopy();
        Syncing.instance.run();
        net.wakePeers();
      },
      // what was just done goes along before the app sleeps
      onHide: () {
        Syncing.instance.run();
        Reminder.plan();
      },
    );
  }
}

class FriskApp extends StatelessWidget {
  const FriskApp({super.key, required this.about});

  /// What the core reported at start; null when the database couldn't be opened.
  final About? about;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([Language.choice, Look.mode]),
    builder: (context, _) => _app(context),
  );

  Widget _app(BuildContext context) => MaterialApp(
    title: 'Frisk',
    debugShowCheckedModeBanner: false,
    theme: friskTheme(Brightness.light),
    darkTheme: friskTheme(Brightness.dark),
    themeMode: Look.mode.value,
    localizationsDelegates: [
      L10n.delegate,
      ...GlobalMaterialLocalizations.delegates,
    ],
    locale: Language.locale,
    supportedLocales: Language.spoken,
    home: about == null
        ? Builder(
            builder: (context) => Scaffold(
              body: Center(
                child: Empty(icon: Ic.alert, title: context.l10n.startFailed),
              ),
            ),
          )
        : Shell(about: about!),
  );
}
