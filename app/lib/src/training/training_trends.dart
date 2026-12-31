import 'package:material_ui/material_ui.dart';

import '../log/day_sheet.dart' show ThinBar;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/trend_chart.dart';
import '../ui/widgets.dart';
import 'exercise_page.dart';
import 'muscles.dart';
import 'session_page.dart';

/// So many sets of a muscle in a week are a good deal (ACSM 2026, for it to grow): then it
/// is all green.
const _plenty = 10.0;

/// "6", "1,5"
String _sets(double v) => n1((v * 2).round() / 2);

/// Trender for the training: how much, of what, and what has come of it.
class TrainingTrendsView extends StatelessWidget {
  const TrainingTrendsView({super.key, required this.from, required this.to});
  final String from, to;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<TrainingTrends>(
      watch: (from, to),
      load: () => core.trainingTrends(from: from, to: to),
      builder: (context, t) => t.times == 0
          ? Empty(
              icon: Ic.dumbbell,
              title: l.noTrainingThen,
              help: l.noTrainingThenHelp,
            )
          : Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _Much(t),
                if (t.progress.isNotEmpty) _Progress(t.progress),
                if (t.muscles.isNotEmpty) _Muscles(t),
                if (t.groups.length > 1) _Groups(t),
              ],
            ),
    );
  }
}

class _Much extends StatelessWidget {
  const _Much(this.t);
  final TrainingTrends t;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return TrendCard(
      title: l.navTraining,
      figure: l.nTimes(t.times),
      lines: [
        [
          durationText(l, t.minutes.round()),
          if (t.sets > 0) l.nSets(t.sets),
          if (t.kg != null) '${n0(t.kg!)} ${l.kgLifted}',
        ].join(' · '),
        if (t.weekly) l.minutesPerWeek else l.minutesPerDay,
      ],
      children: [
        TrendChart(
          id: 'training',
          name: l.navTraining,
          days: [for (final d in t.byMinutes) d.day],
          series: [
            ChartSeries('min', [for (final d in t.byMinutes) d.value]),
          ],
          averages: [
            ChartAverage(l.averageWeek, t.minutes / t.weeks, unit: 'min'),
          ],
          format: n0,
          dayLabel: shortDay,
          height: 150,
        ),
      ],
    );
  }
}

/// A list that shows its first, and all when asked.
class _Some extends StatefulWidget {
  const _Some(this.rows);
  final List<Widget> rows;

  @override
  State<_Some> createState() => _SomeState();
}

class _SomeState extends State<_Some> {
  static const _few = 6;
  bool _all = false;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      ..._all ? widget.rows : widget.rows.take(_few),
      if (widget.rows.length > _few && !_all)
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton(
            style: TextButton.styleFrom(padding: EdgeInsets.zero),
            onPressed: () => setState(() => _all = true),
            child: Text(context.l10n.showAllN('${widget.rows.length}')),
          ),
        ),
    ],
  );
}

/// What each exercise was the first time and the last.
class _Progress extends StatelessWidget {
  const _Progress(this.rows);
  final List<ProgressRow> rows;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return TrendCard(
      title: l.progress,
      lines: [l.progressHelp],
      children: [
        _Some([
          for (final p in rows)
            InkWell(
              onTap: () => openExercise(context, p.id),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 9),
                child: Row(
                  spacing: 10,
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(p.name),
                          Text(
                            p.from == p.to
                                ? l.asBefore(p.to)
                                : '${p.from} → ${p.to}',
                            style: context.even(
                              context.small.copyWith(
                                fontWeight: p.better
                                    ? FontWeight.w700
                                    : FontWeight.w400,
                                color: p.better ? context.colors.primary : null,
                              ),
                            ),
                          ),
                        ],
                      ),
                    ),
                    Text(l.nTimes(p.times), style: context.small),
                    Icon(Ic.chevronRight, size: 18, color: context.frisk.muted),
                  ],
                ),
              ),
            ),
        ]),
      ],
    );
  }
}

class _Muscles extends StatelessWidget {
  const _Muscles(this.t);
  final TrainingTrends t;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return TrendCard(
      title: l.muscles,
      info: l.musclesInfo,
      lines: [l.setsPerWeek],
      children: [
        MuscleFigure({for (final m in t.muscles) m.key: m.sets / _plenty}),
        const SizedBox(height: 12),
        _Some([
          for (final m in t.muscles)
            ThinBar(
              name: m.name,
              share: (m.sets / _plenty).clamp(0, 1),
              value: _sets(m.sets),
            ),
        ]),
      ],
    );
  }
}

/// How it is spread over one's own groups.
class _Groups extends StatelessWidget {
  const _Groups(this.t);
  final TrainingTrends t;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final most = t.groups.first.sets;
    return TrendCard(
      title: l.groups,
      lines: [l.setsPerWeek],
      children: [
        _Some([
          for (final g in t.groups)
            ThinBar(
              name: g.name,
              share: most == 0 ? 0 : g.sets / most,
              value: _sets(g.sets),
            ),
        ]),
      ],
    );
  }
}

String _minutes(L10n l, TrainingWeek w) => w.minutes < w.minutesGoal
    ? l.ofMinutes(n0(w.minutes), n0(w.minutesGoal))
    : l.goalReached('${n0(w.minutes)} min');

String _days(L10n l, TrainingWeek w) => w.strength < w.strengthGoal
    ? l.ofDays('${w.strength}', '${w.strengthGoal}')
    : l.goalReached(l.daysOfStrength(w.strength));

/// The week's training against the public advice, last in the day's card in Logg: the day above
/// is what one ate, and this is a week.
class WeekBars extends StatelessWidget {
  const WeekBars(this.w, {super.key});
  final TrainingWeek w;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    Widget bar(String name, double done, double goal, String value) => ThinBar(
      name: name,
      share: (done / goal).clamp(0, 1),
      value: value,
      onTap: () => openWeek(context, w),
    );
    final pulse = bar(
      l.pulseShort,
      w.minutes,
      w.minutesGoal,
      l.minutesOf(n0(w.minutes), n0(w.minutesGoal)),
    );
    final strength = bar(
      l.strengthShort,
      w.strength.toDouble(),
      w.strengthGoal.toDouble(),
      l.daysOf('${w.strength}', '${w.strengthGoal}'),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(l.trainingThisWeek, style: context.small),
        LayoutBuilder(
          builder: (context, box) => box.maxWidth < 300
              ? Column(children: [pulse, strength])
              : Row(
                  spacing: 18,
                  children: [
                    Expanded(child: pulse),
                    Expanded(child: strength),
                  ],
                ),
        ),
      ],
    );
  }
}

/// What the week is measured against, and what each time gave it.
Future<void> openWeek(BuildContext context, TrainingWeek w) =>
    showAppSheet<void>(
      context,
      (context) {
        final l = context.l10n;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            ThinBar(
              name: l.weekMovement,
              share: (w.minutes / w.minutesGoal).clamp(0, 1),
              value: _minutes(l, w),
            ),
            ThinBar(
              name: l.weekStrength,
              share: (w.strength / w.strengthGoal).clamp(0, 1),
              value: _days(l, w),
            ),
            const SizedBox(height: 10),
            Text(l.weekHelp),
            if (w.sessions.isNotEmpty) ...[
              Heading(l.thisWeek),
              for (final s in w.sessions)
                Hit(
                  title: s.title,
                  detail: longDay(l, s.day),
                  value: [
                    if (s.minutes > 0) '${n0(s.minutes)} min',
                    if (s.strength) l.strengthWord,
                  ].join(' · '),
                  goes: true,
                  onTap: () =>
                      leaveFor(context, (page) => openSession(page, s.id)),
                ),
            ],
          ],
        );
      },
      title: context.l10n.weekTitle,
      width: 460,
    );
