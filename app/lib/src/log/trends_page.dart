import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../library/grocery_page.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../training/training_trends.dart';
import '../ui/trend_chart.dart';
import '../ui/widgets.dart';
import 'body_page.dart';
import 'calendar.dart';
import 'log_page.dart';
import 'log_sheet.dart' show Loggable;

/// To the nearest ten: more would claim too much.
double _tens(double v) => (v / 10).round() * 10;

/// What Trender is about.
enum TrendsOf { food, training, body }

/// Trender: how it goes over the days picked, the same days for all it can be about. Seven unless
/// asked for more.
class TrendsPage extends StatefulWidget {
  const TrendsPage({super.key, required this.onDay});

  /// Opens a day in the log.
  final ValueChanged<String> onDay;

  /// As it was left, for as long as the app runs.
  static final of = ValueNotifier(TrendsOf.food);

  /// To the body's, from anywhere.
  static Future<void> body() {
    of.value = TrendsOf.body;
    return Frame.instance.go(Part.log, tab: 1);
  }

  @override
  State<TrendsPage> createState() => _TrendsPageState();
}

class _TrendsPageState extends State<TrendsPage> {
  /// The days last picked are kept too, while they are that many up to today.
  static int? _period = 7;
  late String _from = _back(_period ??= 7);
  String _to = today();

  @override
  void initState() {
    super.initState();
    TrendsPage.of.addListener(_changed);
  }

  @override
  void dispose() {
    TrendsPage.of.removeListener(_changed);
    super.dispose();
  }

  void _changed() => setState(() {});

  /// "23 nov. – 22 dec.", with the years when they differ.
  String get _span {
    if (_from.substring(0, 4) == _to.substring(0, 4)) {
      return '${shortDay(_from)} – ${shortDay(_to)}';
    }
    final f = DateFormat('d MMM yyyy');
    return '${f.format(dayOf(_from))} – ${f.format(dayOf(_to))}';
  }

  static String _back(int days) =>
      dayText(dayOf(today()).subtract(Duration(days: days - 1)));

  void _last(int days) => setState(() {
    _period = days;
    _from = _back(days);
    _to = today();
  });

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final days = dayOf(_to).difference(dayOf(_from)).inDays + 1;
    final of = TrendsPage.of.value;
    return AppPage(
      part: Part.log,
      maxWidth: 640,
      title: l.navLog,
      action: PageAction(
        l.logIt,
        () => logFood(
          context,
          first: switch (of) {
            TrendsOf.food => Loggable.food,
            TrendsOf.training => Loggable.training,
            TrendsOf.body => Loggable.body,
          },
        ),
      ),
      head: [
        const LogHead(),
        Align(
          alignment: Alignment.centerLeft,
          child: Segmented<TrendsOf>(
            value: of,
            options: [
              (TrendsOf.food, l.navFood),
              (TrendsOf.training, l.navTraining),
              (TrendsOf.body, l.bodyTab),
            ],
            onChanged: (t) => TrendsPage.of.value = t,
          ),
        ),
        const SizedBox(height: 10),
        Align(
          alignment: Alignment.centerLeft,
          child: Segmented<int?>(
            value: _period,
            options: [
              (7, l.period7),
              (30, l.period30),
              (90, l.period90),
              (365, l.periodYear),
            ],
            onChanged: (d) => _last(d!),
          ),
        ),
        const SizedBox(height: 4),
        CalendarButton(
          label: _span,
          from: _from,
          to: _to,
          onDays: (from, to) => setState(() {
            _period = null;
            _from = from;
            _to = to;
          }),
        ),
        // days picked in the calendar: how many; one day leads to its own page
        if (_period == null)
          Wrap(
            alignment: WrapAlignment.center,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(
                days == 1 ? l.oneDay : l.nDaysPicked('$days'),
                style: context.small,
              ),
              if (days == 1)
                TextButton(
                  onPressed: () => widget.onDay(_from),
                  child: Text('${l.openDay} →'),
                ),
            ],
          ),
      ],
      children: [
        if (of == TrendsOf.training)
          TrainingTrendsView(from: _from, to: _to)
        else if (of == TrendsOf.body)
          BodyTrends(from: _from, to: _to)
        else
          Loader<TrendsView>(
            watch: (_from, _to),
            load: () => core.trends(from: _from, to: _to, today: today()),
            builder: (context, t) => Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                _Streak(t),
                if (t.kcal == null)
                  Empty(icon: Ic.chart, title: l.trNothing)
                else ...[
                  _Energy(t),
                  _Burn(t.burn),
                  if (t.weekdays.isNotEmpty) _Weekdays(t),
                  _Macros(t),
                  _Sources(from: _from, to: _to),
                  _Balance(from: _from, to: _to, weekly: t.weekly),
                ],
              ],
            ),
          ),
      ],
    );
  }
}

class _Streak extends StatelessWidget {
  const _Streak(this.t);
  final TrendsView t;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Padding(
      padding: const EdgeInsets.only(top: 14),
      child: Panel(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                CircleAvatar(
                  radius: 27,
                  backgroundColor: context.colors.primaryContainer,
                  child: Icon(Ic.flame, color: context.colors.primary),
                ),
                const SizedBox(width: 14),
                Expanded(
                  child: MergeSemantics(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          '${t.streak}',
                          style: context.text.headlineMedium!.copyWith(
                            fontSize: 32,
                            height: 1.1,
                          ),
                        ),
                        Text(l.trStreak(t.streak), style: context.muted),
                      ],
                    ),
                  ),
                ),
                if (t.bestStreak > 0)
                  Text(l.trBest('${t.bestStreak}'), style: context.small),
              ],
            ),
            if (t.days > 1) ...[
              const SizedBox(height: 10),
              Meter(t.logged / t.days),
              const SizedBox(height: 6),
              Text(
                [
                  l.trLogged('${t.logged}', '${t.days}'),
                  if (t.longest > 1) l.trLongest('${t.longest}'),
                ].join(' · '),
                style: context.small,
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _Energy extends StatelessWidget {
  const _Energy(this.t);
  final TrendsView t;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final goal = t.goalKcal;
    return TrendCard(
      title: l.trEnergy,
      figure: l.kcalValue(n0(t.kcal!)),
      lines: [
        [
          l.trPerDay,
          if (t.withinGoal != null)
            l.trWithin('${t.withinGoal}', '${t.logged}'),
        ].join(' · '),
        if (t.weekly) l.trPerWeek,
      ],
      children: [
        TrendChart(
          id: 'energy',
          name: l.trEnergy,
          days: [for (final d in t.energy) d.day],
          series: [
            ChartSeries(l.kcal, [for (final d in t.energy) d.value]),
          ],
          trend: ChartSeries(t.weekly ? l.trSmoothWeeks : l.trSmoothDays, [
            for (final d in t.energy) d.smooth,
          ]),
          averages: [
            ChartAverage(
              t.weekly ? l.averageWeek : l.averageDay,
              t.kcal,
              goal: goal,
              unit: 'kcal',
            ),
          ],
          format: n0,
          dayLabel: shortDay,
          goal: goal,
          goalLabel: goal == null ? null : l.trGoalAt('${n0(goal)} kcal'),
        ),
      ],
    );
  }
}

class _Burn extends StatelessWidget {
  const _Burn(this.b);
  final BurnView? b;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final b = this.b;
    if (b == null) return TrendCard(title: l.trBurn, lines: [l.trBurnNeed]);
    Widget cell(String t, {bool head = false, bool first = false}) => Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Text(
        t,
        textAlign: first ? TextAlign.start : TextAlign.end,
        style: head ? context.small : context.text.bodyMedium,
      ),
    );
    final eaten = _tens(b.eaten), burned = _tens(b.burned);
    return TrendCard(
      title: l.trBurn,
      figure: l.trBurnValue(signed(eaten - burned)),
      info: l.trBurnHelp,
      lines: [
        l.trBurnLine(n0(eaten), n0(burned)),
        if (b.half > 0) l.trHalfDays(b.half),
      ],
      children: [
        if (b.weeks.isNotEmpty)
          Table(
            children: [
              TableRow(
                children: [
                  cell(l.trWeekCol, head: true, first: true),
                  cell(l.trEatenCol, head: true),
                  cell(l.trBurnedCol, head: true),
                  cell(l.trDiffCol, head: true),
                ],
              ),
              for (final w in b.weeks)
                TableRow(
                  children: [
                    cell(shortDay(w.day), first: true),
                    cell(n0(_tens(w.eaten))),
                    cell(n0(_tens(w.burned))),
                    cell(signed(_tens(w.eaten) - _tens(w.burned))),
                  ],
                ),
            ],
          ),
      ],
    );
  }
}

class _Weekdays extends StatelessWidget {
  const _Weekdays(this.t);
  final TrendsView t;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final goal = t.goalKcal, weekend = t.weekend;
    // any Monday will do to name the days
    final names = [
      for (var i = 0; i < 7; i++)
        DateFormat('EEE').format(DateTime(2024, 1, 1 + i)),
    ];
    return TrendCard(
      title: l.trWeekday,
      lines: [
        l.trPerDay,
        if (weekend != null && weekend.abs() >= 50)
          l.trWeekend(signed(_tens(weekend))),
      ],
      children: [
        TrendChart(
          id: 'weekdays',
          name: l.trWeekday,
          days: [for (var i = 0; i < 7; i++) '$i'],
          series: [ChartSeries(l.kcal, t.weekdays)],
          averages: [
            ChartAverage(l.workdays, t.workdays, goal: goal, unit: 'kcal'),
            ChartAverage(
              l.weekendDays,
              t.weekendDays,
              goal: goal,
              unit: 'kcal',
            ),
          ],
          format: n0,
          dayLabel: (d) => names[int.parse(d)],
          allLabels: true,
          goal: goal,
          goalLabel: goal == null ? null : l.trGoalAt('${n0(goal)} kcal'),
          height: 160,
        ),
      ],
    );
  }
}

class _Macros extends StatelessWidget {
  const _Macros(this.t);
  final TrendsView t;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final days = t.macroDays;
    (String, Color, List<double?>) of(String key) => switch (key) {
      'protein' => (
        l.protein,
        context.frisk.protein,
        [for (final d in days) d.protein],
      ),
      'fat' => (l.fat, context.frisk.fat, [for (final d in days) d.fat]),
      _ => (l.carbs, context.frisk.carbs, [for (final d in days) d.carbs]),
    };
    return TrendCard(
      title: l.trMacros,
      lines: [l.trPerDay],
      children: [
        TrendChart(
          id: 'macros',
          name: l.trMacros,
          days: [for (final d in days) d.day],
          series: [
            for (final (name, color, values) in t.macros.map((m) => of(m.key)))
              ChartSeries(name, values, color: color),
          ],
          stacked: true,
          averages: [
            for (final m in t.macros)
              ChartAverage(
                of(m.key).$1,
                m.grams,
                goal: m.goal,
                unit: 'g',
                color: of(m.key).$2,
              ),
          ],
          kind: ChartKind.average,
          format: n0,
          dayLabel: shortDay,
        ),
      ],
    );
  }
}

/// What gave the most of something.
class _Sources extends StatefulWidget {
  const _Sources({required this.from, required this.to});
  final String from, to;

  @override
  State<_Sources> createState() => _SourcesState();
}

class _SourcesState extends State<_Sources> {
  String _of = 'kcal';

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return TrendCard(
      title: l.trSources,
      children: [
        Chips(
          children: [
            for (final (key, name) in [
              ('kcal', 'Kcal'),
              ('sugars', l.trSugars),
              ('salt', l.trSalt),
              ('satfat', l.trSatfat),
              ('protein', l.protein),
              ('fiber', l.trFiber),
            ])
              Pick(
                name,
                on: _of == key,
                onTap: () => setState(() => _of = key),
              ),
          ],
        ),
        const SizedBox(height: 8),
        Loader<SourcesView>(
          watch: (_of, widget.from, widget.to),
          load: () => core.trendSources(
            nutrient: _of,
            from: widget.from,
            to: widget.to,
          ),
          builder: (context, s) => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                s.top.isEmpty ? l.trNothing : l.trSourcesTotal(s.total),
                style: context.small,
              ),
              for (final r in s.top) _source(context, r),
            ],
          ),
        ),
      ],
    );
  }

  Widget _source(BuildContext context, SourceRow r) {
    final id = r.id;
    final open = switch (r.kind) {
      'recipe' when id != null => () => openRecipe(context, id),
      'grocery' when id != null => () => openGrocery(context, id),
      _ => null,
    };
    return InkWell(
      onTap: open,
      borderRadius: BorderRadius.circular(8),
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 7),
        child: Column(
          children: [
            Row(
              children: [
                Expanded(
                  child: Text.rich(
                    TextSpan(
                      text: r.title,
                      children: [
                        if (r.times > 1)
                          TextSpan(
                            text: '  ${context.l10n.trTimes('${r.times}')}',
                            style: context.small,
                          ),
                      ],
                    ),
                  ),
                ),
                const SizedBox(width: 8),
                Text(r.amount, style: context.text.labelLarge),
                SizedBox(
                  width: 46,
                  child: Text(
                    '${n0(r.share * 100)} %',
                    textAlign: TextAlign.end,
                    style: context.small,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 4),
            Meter(r.share),
          ],
        ),
      ),
    );
  }
}

/// Balans over the days, for those who count that way.
class _Balance extends StatelessWidget {
  const _Balance({required this.from, required this.to, required this.weekly});
  final String from, to;
  final bool weekly;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<BalanceTrend?>(
      watch: (from, to),
      load: () async {
        final now = today();
        final p = await core.profile(day: now);
        return p.tracking != 'balance'
            ? null
            : core.balanceTrend(from: from, to: to, today: now);
      },
      builder: (context, b) => b == null
          ? const SizedBox.shrink()
          : TrendCard(
              title: l.balance,
              figure: b.average == null ? null : n0(b.average!),
              lines: [l.trBalanceHelp],
              children: [
                TrendChart(
                  id: 'balance',
                  name: l.balance,
                  days: [for (final d in b.days) d.day],
                  series: [
                    ChartSeries(l.balance, [for (final d in b.days) d.value]),
                  ],
                  trend: ChartSeries(
                    weekly ? l.trSmoothWeeks : l.trSmoothDays,
                    [for (final d in b.days) d.smooth],
                  ),
                  averages: [
                    ChartAverage(l.trBalanceAverage, b.average, goal: 100),
                  ],
                  format: n0,
                  dayLabel: shortDay,
                  height: 160,
                ),
              ],
            ),
    );
  }
}
