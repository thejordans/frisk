import 'dart:ui';

import 'package:flutter/foundation.dart';
import 'package:intl/intl.dart';

import 'rust/api/app.dart' as core;
import 'ui/widgets.dart';

/// What the app is worded in: chosen on this device, or as the device itself. Only the
/// app's own words; what people wrote is as they wrote it.
class Language {
  Language._();

  /// "sv", "en", or null: as the device.
  static final choice = ValueNotifier<String?>(null);

  static const spoken = [Locale('sv'), Locale('en', 'GB')];

  /// The first of the device's languages that we have, else English.
  static String get current =>
      choice.value ??
      PlatformDispatcher.instance.locales
          .map((l) => l.languageCode)
          .firstWhere(
            (c) => spoken.any((l) => l.languageCode == c),
            orElse: () => 'en',
          );

  static Locale get locale =>
      spoken.firstWhere((l) => l.languageCode == current);

  /// The app's words where there is no screen to ask.
  static L10n get words => lookupL10n(locale);

  /// Dates, numbers and the core in the language in use.
  static void apply() {
    Intl.defaultLocale = locale.toString();
    core.speak(lang: current);
  }

  static Future<void> read() async {
    choice.value = await core.language();
    apply();
  }

  static Future<void> choose(String? lang) async {
    await core.setLanguage(lang: lang);
    choice.value = lang;
    apply();
    Changes.instance.bump();
  }
}
