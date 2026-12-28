import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' show choice, setChoice;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'exercise_page.dart';
import 'signals.dart';
import 'train_page.dart';
import 'trainer.dart';

/// Starts a workout (null: without one) and opens it; the one going on, if there is one.
Future<void> startWorkout(BuildContext context, String? id) async {
  if (Trainer.instance.now == null) {
    final ok = await Trainer.instance.act(
      context,
      (t) => core.startTraining(workout: id, day: today(), now: t),
    );
    if (!ok) return;
    // now one sees what it is for
    Signals.allow();
  }
  if (context.mounted) await openTraining(context);
}

/// Starts one exercise by itself, done as the row says, and opens it.
Future<void> startExercise(BuildContext context, RowDraft row) async {
  final ok = await Trainer.instance.act(
    context,
    (t) => core.startExercise(row: row, day: today(), now: t),
  );
  if (!ok) return;
  Signals.allow();
  if (context.mounted) await openTraining(context);
}

/// "Starta ett pass" in Logga: one of my workouts, without one, or only a clock.
Future<void> openStart(BuildContext context) async {
  if (Trainer.instance.now != null) return openTraining(context);
  await showAppSheet<void>(
    context,
    (context) => Loader<List<WorkoutGroup>>(
      load: core.workouts,
      builder: (context, groups) {
        final l = context.l10n;
        final seen = <String>{};
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final g in groups) ...[
              if (g.name.isNotEmpty)
                Padding(
                  padding: const EdgeInsets.only(top: 12, bottom: 2),
                  child: Kicker(g.name),
                ),
              for (final w in g.rows)
                // in several groups: the first is enough
                if (seen.add(w.id))
                  Hit(
                    title: w.name,
                    detail: agoText(l, w.lastDay),
                    value: l.minutes('${w.minutes}'),
                    onTap: () =>
                        leaveFor(context, (page) => startWorkout(page, w.id)),
                  ),
            ],
            if (groups.isNotEmpty) const SizedBox(height: 14),
            Hit(
              icon: Ic.plus,
              title: l.withoutWorkout,
              detail: l.withoutWorkoutHelp,
              onTap: () =>
                  leaveFor(context, (page) => startWorkout(page, null)),
            ),
            Hit(
              icon: Ic.clock,
              title: l.onlyClock,
              detail: l.onlyClockHelp,
              goes: true,
              last: true,
              onTap: () => openClock(context),
            ),
          ],
        );
      },
    ),
    title: context.l10n.start,
    width: 460,
  );
}

/// A clock of its own: counting down, up, or intervals.
Future<void> openClock(BuildContext context) => showAppSheet<void>(
  context,
  (_) => const _ClockForm(),
  title: context.l10n.onlyClock,
  width: 420,
);

class _ClockForm extends StatefulWidget {
  const _ClockForm();

  @override
  State<_ClockForm> createState() => _ClockFormState();
}

class _ClockFormState extends State<_ClockForm> {
  String _kind = 'intervals';
  int _down = 300, _work = 20, _rest = 10, _rounds = 8;

  /// Rounds until one stops.
  bool _open = false;

  @override
  void initState() {
    super.initState();
    // as it was last time
    choice(key: 'clock').then((v) {
      final p = v?.split(' ') ?? const [];
      if (!mounted || p.length < 5) return;
      int n(int i, int or) => int.tryParse(p[i]) ?? or;
      setState(() {
        _kind = p[0];
        _down = n(1, 300);
        _work = n(2, 20);
        _rest = n(3, 10);
        _rounds = n(4, 8);
        _open = p.elementAtOrNull(5) == 'open';
      });
    });
  }

  Future<void> _start() async {
    setChoice(
      key: 'clock',
      value: '$_kind $_down $_work $_rest $_rounds${_open ? ' open' : ''}',
    );
    final ok = await Trainer.instance.act(
      context,
      (t) => core.startTimer(
        kind: _kind,
        seconds: _kind == 'down' ? _down : _work,
        rest: _rest,
        rounds: _open && _kind == 'intervals' ? 0 : _rounds,
        now: t,
      ),
    );
    if (!ok || !mounted) return;
    Signals.allow();
    leaveFor(context, openTraining);
  }

  /// By fives when it is short, by half minutes when it is long.
  static int _by(int s, int dir) {
    final step = switch (dir > 0 ? s : s - 1) {
      < 60 => 5,
      < 300 => 15,
      _ => 60,
    };
    return (s + dir * step).clamp(5, 7200);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    Widget row(String name, String value, void Function(int) step) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 6,
      children: [
        Text(name, style: context.small),
        BigStep(value: value, unit: '', onStep: step),
      ],
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Align(
          alignment: Alignment.centerLeft,
          child: Segmented<String>(
            value: _kind,
            options: [
              ('intervals', l.intervals),
              ('down', l.countdown),
              ('up', l.stopwatch),
            ],
            onChanged: (k) => setState(() => _kind = k),
          ),
        ),
        const SizedBox(height: 18),
        if (_kind == 'down')
          row(
            l.timeWord,
            mmss(_down),
            (d) => setState(() => _down = _by(_down, d)),
          ),
        if (_kind == 'intervals')
          Column(
            spacing: 14,
            children: [
              row(
                l.work,
                mmss(_work),
                (d) => setState(() => _work = _by(_work, d)),
              ),
              row(
                l.rest,
                mmss(_rest),
                (d) => setState(() => _rest = (_rest + d * 5).clamp(0, 600)),
              ),
              row(
                l.rounds,
                _open ? '∞' : '$_rounds',
                (d) => setState(() {
                  // back to how many it was
                  if (!_open) _rounds = (_rounds + d).clamp(1, 100);
                  _open = false;
                }),
              ),
              CheckRow(
                l.untilIStop,
                on: _open,
                onChanged: (on) => setState(() => _open = on),
              ),
            ],
          ),
        SheetActions(
          main: FilledButton.icon(
            onPressed: _start,
            icon: const Icon(Ic.play),
            label: Text(l.start),
          ),
        ),
      ],
    );
  }
}
