import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' show choice, setChoice;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'signals.dart';

/// "1:05", "1:02:09".
String mmss(num seconds) {
  final s = seconds < 0 ? 0 : seconds.floor();
  String two(int n) => n.toString().padLeft(2, '0');
  return s >= 3600
      ? '${s ~/ 3600}:${two(s ~/ 60 % 60)}:${two(s % 60)}'
      : '${s ~/ 60}:${two(s % 60)}';
}

/// What a clock shows at a time (ms): counting down whole seconds, or up.
int clockSeconds(ClockView c, int now) {
  final until = c.until;
  return c.kind == 'up' || until == null
      ? ((now - c.from) / 1000).floor()
      : ((until - now) / 1000).ceil().clamp(0, 1 << 31);
}

/// The workout going on, if there is one, whichever page shows. The core has it and keeps
/// it (`app/train.rs`); here is only the time passing, and the sounds.
class Trainer extends ChangeNotifier with WidgetsBindingObserver {
  Trainer._();
  static final instance = Trainer._();

  TrainingView? now;

  /// Its page is open; when it isn't, a bar at the bottom leads to it.
  bool get shown => _shown;
  bool _shown = false;
  set shown(bool v) {
    if (v == _shown) return;
    _shown = v;
    notifyListeners();
  }

  bool sound = true;

  /// The time now, some times a second while there is something to count.
  final beat = ValueNotifier(DateTime.now().millisecondsSinceEpoch);
  Timer? _timer;
  Future<void> _turn = Future.value();

  /// What has been heard already.
  final _rung = <Object>{};

  static int get time => DateTime.now().millisecondsSinceEpoch;

  /// When the app starts: one may have been going on when it was closed.
  Future<void> begin() async {
    WidgetsBinding.instance.addObserver(this);
    sound = await choice(key: 'training_sound') != 'off';
    await refresh();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed && now != null) refresh();
  }

  Future<void> mute() async {
    sound = !sound;
    notifyListeners();
    _plan();
    await setChoice(key: 'training_sound', value: sound ? null : 'off');
  }

  /// One after the other, so that the last answer is about the last thing done.
  Future<void> _do(Future<TrainingView?> Function(int now) f) {
    final done = _turn.then((_) async {
      final v = await f(time);
      now = v;
      _rung.removeWhere((x) => x is int && x < time - 60000);
      _tick();
      notifyListeners();
      _plan();
    });
    _turn = done.catchError((_) {});
    return done;
  }

  Future<void> refresh() => _do((t) => core.training(now: t));

  /// Does something with the workout, or says what was wrong.
  Future<bool> act(
    BuildContext context,
    Future<TrainingView?> Function(int now) f,
  ) async {
    final messenger = ScaffoldMessenger.of(context);
    final l = context.l10n;
    try {
      await _do(f);
      return true;
    } catch (e) {
      say(messenger, problem(l, e));
      return false;
    }
  }

  /// It is over: logged, or thrown away.
  Future<void> gone() async {
    now = null;
    _tick();
    notifyListeners();
    _plan();
  }

  void _plan() => Signals.plan(now?.alarms ?? const [], sound: sound);

  void _tick() {
    if (now == null) {
      _timer?.cancel();
      _timer = null;
      return;
    }
    beat.value = time;
    _timer ??= Timer.periodic(
      const Duration(milliseconds: 200),
      (_) => _beat(),
    );
  }

  void _beat() {
    final t = beat.value = time;
    for (final a in now?.alarms ?? const <AlarmView>[]) {
      if (a.at > t) {
        // the last seconds before one has to be ready
        final left = ((a.at - t) / 1000).ceil();
        if (left <= 3 && a.kind != 'mark' && _rung.add((a.at, left))) {
          Signals.give('tick', sound: sound);
        }
        break;
      }
      if (!_rung.add(a.at)) continue;
      // not for what happened while the app slept: the phone has said it
      if (t - a.at < 2500) Signals.give(a.kind, sound: sound);
      if (a.kind != 'mark') refresh();
    }
  }
}

/// Built again as the time goes.
class Beat extends StatelessWidget {
  const Beat(this.builder, {super.key});
  final Widget Function(BuildContext context, int now) builder;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: Trainer.instance.beat,
    builder: (context, now, _) =>
        // the clocks stand still while paused
        builder(context, Trainer.instance.now?.paused ?? now),
  );
}
