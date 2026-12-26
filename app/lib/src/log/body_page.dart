import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/trend_chart.dart';
import '../ui/widgets.dart';
import 'body_form.dart';
import 'log_page.dart';
import 'log_sheet.dart' show Loggable;

String _back(int days) =>
    dayText(dayOf(today()).subtract(Duration(days: days - 1)));

/// Kropp: the weight, the measurements one follows and what they come to, over months.
class BodyPage extends StatefulWidget {
  const BodyPage({super.key});

  @override
  State<BodyPage> createState() => _BodyPageState();
}

class _BodyPageState extends State<BodyPage> {
  /// How many days; none: all there is.
  int? _period = 90;

  Future<(BodyView, String)> _load() async {
    final to = today();
    final from = _back(_period ?? 90);
    final b = await core.body(from: from, to: to, today: to);
    final since = b.since;
    if (_period != null || since == null || since.compareTo(from) >= 0) {
      return (b, from);
    }
    return (await core.body(from: since, to: to, today: to), since);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<(BodyView, String)>(
      watch: _period,
      load: _load,
      builder: (context, data) {
        final (b, from) = data;
        return AppPage(
          part: Part.log,
          maxWidth: 640,
          title: l.navLog,
          action: PageAction(
            l.logIt,
            () => logFood(context, first: Loggable.body),
          ),
          head: [
            const LogHead(),
            if (b.since != null)
              Align(
                alignment: Alignment.centerLeft,
                child: Segmented<int?>(
                  value: _period,
                  options: [
                    (90, l.period90),
                    (365, l.periodYear),
                    (null, l.periodAll),
                  ],
                  onChanged: (d) => setState(() => _period = d),
                ),
              ),
          ],
          children: [
            if (b.since == null)
              Empty(icon: Ic.scale, title: l.bodyEmpty, help: l.bodyEmptyHelp)
            else ...[
              _Weight(b.weight, from),
              _Head(l.measuresTitle, info: const HowToMeasure()),
              for (final m in b.measures) _measure(context, m, from),
              Hit(
                accent: true,
                goes: true,
                title: l.chooseMeasures,
                onTap: () => chooseMeasures(context),
              ),
              if (b.worked.isNotEmpty) ...[
                _Head(l.workedTitle),
                for (final w in b.worked) _worked(context, w, from),
              ],
            ],
          ],
        );
      },
    );
  }

  Widget _measure(BuildContext context, MeasureView m, String from) {
    final l = context.l10n;
    final v = m.value;
    return _Row(
      measureName(l, m.key),
      detail: v == null ? l.notMeasured : _since(l, m.key, m.change),
      value: v == null ? '' : '${numText(v)} ${m.unit}',
      onTap: v == null
          ? () => logFood(context, first: Loggable.body)
          : () => openMeasure(context, m.key, from),
    );
  }

  Widget _worked(BuildContext context, WorkedView w, String from) {
    final l = context.l10n;
    final v = w.value;
    final name = measureName(l, w.key);
    return _Row(
      name,
      info: Info(name, switch (w.key) {
        'waist_height' => l.wWaistHeightInfo,
        'body_fat' => l.wBodyFatInfo,
        _ => l.wVisceralInfo,
      }, low: true),
      detail: v == null ? _needs(l, w.needs) : _since(l, w.key, w.change),
      tag: switch (w.level) {
        'good' => (l.levelGood, false),
        'raised' => (l.levelRaised, true),
        'high' => (l.levelHigh, true),
        _ => null,
      },
      value: v == null ? '' : _worth(l, w.key, v),
      onTap: v == null ? null : () => openMeasure(context, w.key, from),
    );
  }

  /// What to do for it to be worked out: what is measured first, then the profile.
  String _needs(L10n l, List<String> needs) {
    final said = {
      'sex': l.missSex,
      'height': l.missHeight,
      'birth_date': l.missBirth,
    };
    final tape = [
      for (final k in needs)
        if (k != 'weight' && !said.containsKey(k))
          measureName(l, k).toLowerCase(),
    ];
    final profile = [for (final k in needs) ?said[k]];
    return [
      if (tape.isNotEmpty) l.needsMeasure(tape.join(', ')),
      if (needs.contains('weight')) l.needsWeight,
      if (profile.isNotEmpty) l.needsProfile(profile.join(', ')),
    ].join(' · ');
  }
}

/// No more figures than it is sure of.
String _worth(L10n l, String key, double v) => switch (key) {
  'waist_height' => NumberFormat('0.00').format(v),
  'body_fat' => l.roughly('${n0(v)} %'),
  'visceral' => l.roughly('${n0((v / 10).round() * 10)} cm²'),
  _ => numText(v),
};

/// "−2 cm sedan 3 okt."
String _since(L10n l, String key, MeasureChange? c) {
  if (c == null) return '';
  final (by, digits, String Function(String) said) = switch (key) {
    'waist_height' => (c.by, 2, (n) => n),
    'body_fat' || 'fat' => (c.by, 1, l.percentPoints),
    'visceral' => ((c.by / 10).round() * 10.0, 0, (n) => '$n cm²'),
    _ => (c.by, 1, (n) => '$n cm'),
  };
  final day = shortDay(c.since);
  // "−2" and not "−2,0"
  final n = by == by.roundToDouble() ? 0 : digits;
  final s = signed(by, digits: n);
  return s.startsWith('±')
      ? l.unchangedSince(day)
      : l.changeSince(said(s), day);
}

class _Head extends StatelessWidget {
  const _Head(this.title, {this.info});
  final String title;
  final Widget? info;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 20),
    child: Row(
      children: [
        Semantics(
          header: true,
          child: Text(
            title,
            style: context.text.titleMedium!.copyWith(fontSize: 19),
          ),
        ),
        SizedBox(height: 40, child: info),
      ],
    ),
  );
}

/// Something measured or worked out: its name, how it changes, and what it is now.
class _Row extends StatelessWidget {
  const _Row(
    this.name, {
    this.info,
    this.detail = '',
    this.tag,
    this.value = '',
    this.onTap,
  });
  final String name, detail, value;
  final Widget? info;

  /// What it means, and whether that is something to look at.
  final (String, bool)? tag;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => InkWell(
    onTap: onTap,
    child: Container(
      constraints: const BoxConstraints(minHeight: 60),
      padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 6),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: context.frisk.line)),
      ),
      child: Row(
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  children: [
                    Flexible(child: Text(name)),
                    ?info,
                  ],
                ),
                if (detail.isNotEmpty) Text(detail, style: context.small),
              ],
            ),
          ),
          if (tag case (final said, final look)?)
            Padding(
              padding: const EdgeInsets.only(left: 4),
              child: Mark(said, treat: look),
            ),
          if (value.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(left: 10),
              child: Text(
                value,
                style: context.even(
                  context.text.titleSmall!.copyWith(fontSize: 16),
                ),
              ),
            ),
          if (onTap != null)
            Padding(
              padding: const EdgeInsets.only(left: 8),
              child: Icon(
                Ic.chevronRight,
                size: 18,
                color: context.frisk.muted,
              ),
            ),
        ],
      ),
    ),
  );
}

/// One of them over time, and each time it was measured, to be looked at or changed.
Future<void> openMeasure(BuildContext context, String key, String from) {
  final l = context.l10n;
  return showAppSheet<void>(
    context,
    (_) => _History(key, from),
    title: key == 'weight' ? l.allWeighings : measureName(l, key),
    width: 600,
  );
}

class _History extends StatelessWidget {
  const _History(this.of, this.from);
  final String of, from;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final worked = const ['waist_height', 'body_fat', 'visceral'].contains(of);
    return Loader<MeasureHistory>(
      load: () => core.measureHistory(key: of, from: from, to: today()),
      builder: (context, h) {
        String say(double v) =>
            worked ? _worth(l, of, v) : '${numText(v)} ${h.unit}';
        String short(double v) =>
            of == 'waist_height' ? NumberFormat('0.00').format(v) : n1(v);
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            // the weight has its curve on the page
            if (of != 'weight' && h.times.length > 1) ...[
              TrendChart(
                id: 'measure',
                name: measureName(l, of),
                days: [for (final d in h.days) d.day],
                series: [
                  ChartSeries(measureName(l, of), [
                    for (final d in h.days) d.value,
                  ]),
                ],
                averages: [
                  ChartAverage(l.viewAverage, h.average, unit: h.unit),
                  ChartAverage(l.trLowest, h.lowest, unit: h.unit),
                  ChartAverage(l.trHighest, h.highest, unit: h.unit),
                ],
                kind: ChartKind.line,
                fitted: true,
                format: short,
                dayLabel: shortDay,
              ),
              if (h.weekly) Text(l.pointWeek, style: context.small),
              const SizedBox(height: 18),
              Text(l.everyTime, style: context.small),
            ],
            for (final t in h.times)
              Hit(
                title: longDay(l, t.day),
                value: say(t.value),
                goes: !worked,
                onTap: worked ? null : () => openBody(context, t.day),
              ),
          ],
        );
      },
    );
  }
}

class _Weight extends StatelessWidget {
  const _Weight(this.w, this.from);
  final WeightTrend? w;
  final String from;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final w = this.w;
    if (w == null) return TrendCard(title: l.trWeight, lines: [l.trNoWeight]);
    final rate = w.rate, goal = w.goal, way = w.way, goalDay = w.goalDay;
    return TrendCard(
      title: l.trWeight,
      figure: '${n1(w.kg)} kg',
      lines: [
        [
          if ((w.trend - w.kg).abs() >= 0.05) '${l.trTrend} ${n1(w.trend)} kg',
          rate == null ? l.trNeedWeighings : l.trPace(signed(rate, digits: 1)),
          if (w.atGoal)
            l.trAtGoal
          else if (goal != null)
            l.weightLeft(n1((w.trend - goal).abs())),
        ].join(' · '),
        if (w.weeksLeft != null && goalDay != null)
          l.trWeeksLeft(
            '${w.weeksLeft}',
            DateFormat('MMMM yyyy').format(dayOf(goalDay)),
          ),
      ],
      children: [
        TrendChart(
          id: 'weight',
          name: l.trWeight,
          days: [for (final d in w.days) d.day],
          series: [
            ChartSeries(l.trWeighing, [for (final d in w.days) d.value]),
          ],
          trend: ChartSeries(l.trTrend, [for (final d in w.days) d.smooth]),
          averages: [
            if (way != null && goal != null)
              ChartAverage(
                l.trWay(n1(way.from), n1(goal)),
                way.done < 0 ? 0 : way.share,
                goal: 1,
                text: way.done < 0
                    ? l.trWayAway(n1(-way.done))
                    : l.trWayDone(n1(way.done), n1(way.total)),
              ),
            ChartAverage(l.viewAverage, w.average, unit: 'kg'),
            ChartAverage(l.trLowest, w.lowest, unit: 'kg'),
            ChartAverage(l.trHighest, w.highest, unit: 'kg'),
          ],
          kind: ChartKind.line,
          fitted: true,
          format: n1,
          dayLabel: shortDay,
          goal: goal,
          goalLabel: goal == null ? null : l.trGoalAt('${n1(goal)} kg'),
        ),
        const SizedBox(height: 4),
        Hit(
          accent: true,
          goes: true,
          last: true,
          title: l.allWeighings,
          onTap: () => openMeasure(context, 'weight', from),
        ),
      ],
    );
  }
}
