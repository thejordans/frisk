import 'dart:async';

import 'package:wakelock_plus/wakelock_plus.dart';

/// Keeps the screen on while something is cooked: as long as a recipe is open, but not all
/// night when it is left open.
class Awake {
  Awake._();
  static const _long = Duration(hours: 3);
  static int _pages = 0;
  static Timer? _end;

  static void on() {
    _pages++;
    _set(true);
  }

  static void off() {
    _pages--;
    if (_pages == 0) _set(false);
  }

  static void _set(bool on) {
    _end?.cancel();
    _end = on ? Timer(_long, () => _set(false)) : null;
    // a computer that can't: then the screen goes dark as always
    WakelockPlus.toggle(enable: on).catchError((_) {});
  }
}
