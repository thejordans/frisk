import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../library/grocery_page.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/trend_chart.dart';
import '../ui/widgets.dart';
import 'calendar.dart';

Future<void> openTrends(BuildContext context) => Navigator.push(
  context,
  MaterialPageRoute(builder: (_) => const TrendsPage()),
);

/// "+0,3", "−120", "±0"
String signed(double v, {int digits = 0}) {
  final f = NumberFormat(digits == 0 ? '#,##0' : '#,##0.${'0' * digits}', 'sv');
  final s = f.format(v.abs());
  if (s == f.format(0)) return '±$s';
  return '${v > 0 ? '+' : '−'}$s';
}

String _n1(double v) => NumberFormat('#,##0.0', 'sv').format(v);

/// To the nearest ten: more would claim too much.
double _tens(double v) => (v / 10).round() * 10;

/// Trender: how it goes over the days picked. Seven unless asked for more.
class TrendsPage extends StatefulWidget {
  const TrendsPage({super.key});

  @override
  State<TrendsPage> createState() => _TrendsPageState();
}

class _TrendsPageState extends State<TrendsPage> {
  int? _period = 7;
  late String _from = _back(7);
  String _to = today();

  /// "23 nov. – 22 dec.", with the years when they differ.
  String get _span {
    if (_from.substring(0, 4) == _to.substring(0, 4)) {
      return '${shortDay(_from)} – ${shortDay(_to)}';
    }
    final f = DateFormat('d MMM yyyy', 'sv');
    return '${f.format(dayOf(_from))} – ${f.format(dayOf(_to))}';
  }

  static String _back(int days) =>
      dayText(dayOf(today()).subtract(Duration(days: days - 1)));

  void _last(int days) => setState(() {
    _period = days;
    _from = _back(days);
    _to = today();
  });

  Future<void> _pick() async {
    final days = await pickDays(context, _from, _to);
    if (days == null || !mounted) return;
    setState(() {
      _period = null;
      _from = days.$1;
      _to = days.$2;
    });
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(title: Text(l.trends)),
      body: Loader<TrendsView>(
        watch: (_from, _to),
        load: () => core.trends(from: _from, to: _to, today: today()),
        builder: (context, t) => PageList(
          maxWidth: 620,
          children: [
            Wrap(
              spacing: 8,
              runSpacing: 4,
              children: [
                for (final (days, name) in [
                  (7, l.period7),
                  (30, l.period30),
                  (90, l.period90),
                  (365, l.periodYear),
                ])
                  ChoiceChip(
                    label: Text(name),
                    showCheckmark: false,
                    selected: _period == days,
                    onSelected: (_) => _last(days),
                  ),
                ActionChip(
                  avatar: const Icon(Icons.calendar_month, size: 18),
                  label: Text(_span, semanticsLabel: '${l.pickDays}: $_span'),
                  tooltip: l.pickDays,
                  onPressed: _pick,
                ),
              ],
            ),
            _Streak(t),
            _Weight(t.weight),
            if (t.kcal == null)
              Empty(icon: Icons.insights, title: l.trNothing)
            else ...[
              _Energy(t),
              _Burn(t.burn),
              if (t.weekdays.isNotEmpty) _Weekdays(t),
              _Macros(t),
              _Sources(from: _from, to: _to),
              _Balance(from: _from, to: _to),
            ],
          ],
        ),
      ),
    );
  }
}

/// A card: what it is, its figure, a line about it, and the rest.
class _Card extends StatelessWidget {
  const _Card({
    required this.title,
    this.figure,
    this.lines = const [],
    this.children = const [],
  });

  final String title;
  final String? figure;
  final List<String> lines;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 14),
    child: Panel(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.end,
            spacing: 12,
            children: [
              Semantics(
                header: true,
                child: Text(title, style: context.text.titleMedium),
              ),
              if (figure != null) Text(figure!, style: context.text.titleLarge),
              const SizedBox(width: double.infinity),
            ],
          ),
          for (final line in lines)
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: Text(line, style: context.small),
            ),
          if (children.isNotEmpty) const SizedBox(height: 6),
          ...children,
        ],
      ),
    ),
  );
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
                Icon(
                  Icons.local_fire_department,
                  color: t.streak > 0
                      ? context.frisk.copper
                      : context.frisk.muted,
                ),
                const SizedBox(width: 8),
                Text('${t.streak}', style: context.text.headlineMedium),
                const SizedBox(width: 8),
                Expanded(child: Text(l.trStreak(t.streak))),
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

class _Weight extends StatelessWidget {
  const _Weight(this.w);
  final WeightTrend? w;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final w = this.w;
    if (w == null) return _Card(title: l.trWeight, lines: [l.trNoWeight]);
    final rate = w.rate, goal = w.goal, way = w.way, goalDay = w.goalDay;
    return _Card(
      title: l.trWeight,
      figure: '${_n1(w.kg)} kg',
      lines: [
        [
          if ((w.trend - w.kg).abs() >= 0.05) '${l.trTrend} ${_n1(w.trend)} kg',
          rate == null ? l.trNeedWeighings : l.trPace(signed(rate, digits: 1)),
          if (w.atGoal) l.trAtGoal,
        ].join(' · '),
        if (w.weeksLeft != null && goalDay != null)
          l.trWeeksLeft(
            '${w.weeksLeft}',
            DateFormat('MMMM yyyy', 'sv').format(dayOf(goalDay)),
          ),
      ],
      children: [
        TrendChart(
          name: l.trWeight,
          data: w.days,
          dots: true,
          valueName: l.trWeighing,
          smoothName: l.trTrend,
          format: _n1,
          dayLabel: shortDay,
          goal: goal,
          goalLabel: goal == null ? null : l.trGoalAt('${_n1(goal)} kg'),
        ),
        const SizedBox(height: 8),
        if (way != null && goal != null) ...[
          Text(
            l.trWay(_n1(way.from), _n1(goal)),
            style: context.text.labelLarge,
          ),
          const SizedBox(height: 4),
          Meter(way.share),
          const SizedBox(height: 4),
          Text(
            way.done < 0
                ? l.trWayAway(_n1(-way.done))
                : l.trWayDone(_n1(way.done), _n1(way.total)),
            style: context.small,
          ),
          const SizedBox(height: 6),
        ],
        Text(
          l.trWeightRange(_n1(w.average), _n1(w.lowest), _n1(w.highest)),
          style: context.small,
        ),
      ],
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
    return _Card(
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
          name: l.trEnergy,
          data: t.energy,
          valueName: t.weekly ? l.trKcalWeek : l.trKcalDay,
          smoothName: t.weekly ? l.trSmoothWeeks : l.trSmoothDays,
          format: n0,
          dayLabel: shortDay,
          goal: goal,
          goalLabel: goal == null ? null : l.trGoalAt(n0(goal)),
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
    if (b == null) return _Card(title: l.trBurn, lines: [l.trBurnNeed]);
    Widget cell(String t, {bool head = false, bool first = false}) => Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Text(
        t,
        textAlign: first ? TextAlign.start : TextAlign.end,
        style: head ? context.small : context.text.bodyMedium,
      ),
    );
    final eaten = _tens(b.eaten), burned = _tens(b.burned);
    return _Card(
      title: l.trBurn,
      figure: l.trBurnValue(signed(eaten - burned)),
      lines: [l.trBurnLine(n0(eaten), n0(burned)), l.trBurnHelp],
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
        DateFormat('EEE', 'sv').format(DateTime(2024, 1, 1 + i)),
    ];
    return _Card(
      title: l.trWeekday,
      lines: [
        l.trPerDay,
        if (weekend != null && weekend.abs() >= 50)
          l.trWeekend(signed(_tens(weekend))),
      ],
      children: [
        TrendChart(
          name: l.trWeekday,
          data: [
            for (final (i, v) in t.weekdays.indexed)
              TrendColumn(day: '$i', value: v),
          ],
          valueName: l.kcal,
          format: n0,
          dayLabel: (d) => names[int.parse(d)],
          allLabels: true,
          goal: goal,
          goalLabel: goal == null ? null : l.trGoalAt(n0(goal)),
          height: 150,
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
    return _Card(
      title: l.trMacros,
      lines: [l.trPerDay],
      children: [
        for (final m in t.macros)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 5),
            child: Column(
              children: [
                Row(
                  children: [
                    Expanded(
                      child: Text(switch (m.key) {
                        'protein' => l.protein,
                        'carbs' => l.carbs,
                        _ => l.fat,
                      }),
                    ),
                    Text(
                      '${n0(m.grams)}${m.goal == null ? '' : '/${n0(m.goal!)}'} g',
                      style: context.text.labelLarge,
                    ),
                  ],
                ),
                if ((m.goal ?? 0) > 0) ...[
                  const SizedBox(height: 4),
                  Meter(
                    m.grams / m.goal!,
                    color: switch (m.key) {
                      'protein' => context.colors.primary,
                      'carbs' => context.frisk.carbs,
                      _ => context.frisk.copper,
                    },
                  ),
                ],
              ],
            ),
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
    return _Card(
      title: l.trSources,
      children: [
        Wrap(
          spacing: 8,
          runSpacing: 4,
          children: [
            for (final (key, name) in [
              ('kcal', 'Kcal'),
              ('sugars', l.trSugars),
              ('salt', l.trSalt),
              ('satfat', l.trSatfat),
              ('protein', l.protein),
              ('fiber', l.trFiber),
            ])
              ChoiceChip(
                label: Text(name),
                showCheckmark: false,
                selected: _of == key,
                onSelected: (_) => setState(() => _of = key),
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
  const _Balance({required this.from, required this.to});
  final String from, to;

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
          : _Card(
              title: l.balance,
              figure: b.average == null ? null : n0(b.average!),
              lines: [l.trBalanceHelp],
              children: [
                TrendChart(
                  name: l.balance,
                  data: b.days,
                  valueName: l.balance,
                  smoothName:
                      from.compareTo(
                            dayText(
                              dayOf(to).subtract(const Duration(days: 90)),
                            ),
                          ) <
                          0
                      ? l.trSmoothWeeks
                      : l.trSmoothDays,
                  format: n0,
                  dayLabel: shortDay,
                  height: 150,
                ),
              ],
            ),
    );
  }
}
