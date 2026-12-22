import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../profile/copies.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../tips/tips.dart';
import '../ui/widgets.dart';
import '../ui/nutrition_table.dart';
import 'calendar.dart';
import 'log_sheet.dart';
import 'trends_page.dart';

/// Logg: a day's meals and how it stands against the goals.
class LogPage extends StatefulWidget {
  const LogPage({super.key});

  @override
  State<LogPage> createState() => _LogPageState();
}

class _LogPageState extends State<LogPage> with WidgetsBindingObserver {
  String _day = today();

  /// The date when the day was picked: left open overnight, today's page moves on.
  String _asOf = today();

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed || _asOf == today()) return;
    setState(() {
      if (_day == _asOf) _day = today();
      _asOf = today();
    });
  }

  void _go(String day) => setState(() {
    _day = day;
    _asOf = today();
  });

  void _move(int days) => _go(dayText(dayOf(_day).add(Duration(days: days))));

  Future<void> _pick() async {
    final d = await pickDay(context, _day);
    if (d != null && mounted) _go(d);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(
        centerTitle: true,
        leading: IconButton(
          icon: const Icon(Icons.chevron_left),
          tooltip: l.previousDay,
          onPressed: () => _move(-1),
        ),
        title: TextButton.icon(
          onPressed: _pick,
          iconAlignment: IconAlignment.end,
          icon: const Icon(Icons.expand_more),
          label: Text(
            dayName(l, _day),
            style: context.text.titleLarge!.copyWith(
              color: context.colors.onSurface,
            ),
            semanticsLabel: '${l.pickDay}: ${dayName(l, _day)}',
          ),
        ),
        actions: [
          IconButton(
            icon: const Icon(Icons.chevron_right),
            tooltip: l.nextDay,
            onPressed: () => _move(1),
          ),
        ],
      ),
      body: Loader<DayView>(
        watch: _day,
        load: () => core.dayView(day: _day),
        builder: (context, d) => PageList(
          maxWidth: 560,
          children: [
            if (_day == today()) const CopyReminder(),
            _Summary(d),
            for (final m in d.meals) _Meal(day: d, meal: m),
            if (d.partly)
              Padding(
                padding: const EdgeInsets.only(top: 16),
                child: Text(l.partly, style: context.small),
              ),
          ],
        ),
      ),
    );
  }
}

class _Summary extends StatelessWidget {
  const _Summary(this.d);
  final DayView d;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final goal = d.goalKcal;
    // what the ring says: its number, words, share, whether over, and what is beside it
    final (big, words, share, over, left, right) = switch (d.tracking) {
      'points' => (
        n0((d.pointsBudget - d.points).abs()),
        d.points > d.pointsBudget ? l.pointsOver : l.pointsLeft,
        d.points / d.pointsBudget,
        d.points > d.pointsBudget,
        (n0(d.points), l.eaten),
        (n0(d.pointsBudget), l.budget),
      ),
      'balance' => (
        n0(d.balance?.score ?? 0),
        l.balance,
        (d.balance?.score ?? 0) / 100,
        false,
        d.showKcal ? (n0(d.kcal), l.kcal) : null,
        d.showKcal && goal != null ? (n0(goal), l.goal) : null,
      ),
      _ when goal != null => (
        n0((goal - d.kcal).abs()),
        d.kcal > goal ? l.kcalOver : l.kcalLeft,
        d.kcal / goal,
        d.kcal > goal,
        (n0(d.kcal), l.eaten),
        (n0(goal), l.goal),
      ),
      _ => (n0(d.kcal), l.kcal, 0.0, false, null, null),
    };
    final showMacros = d.tracking == 'kcal' || d.showKcal;
    return Panel(
      child: Column(
        children: [
          Wrap(
            alignment: WrapAlignment.spaceBetween,
            spacing: 8,
            children: [
              ActionChip(
                avatar: const Icon(Icons.insights, size: 18),
                label: Text(l.trends),
                onPressed: () => openTrends(context),
              ),
              ActionChip(
                avatar: const Icon(Icons.monitor_weight_outlined, size: 18),
                label: Text(
                  d.weight == null
                      ? l.weightAdd
                      : '${numText(d.weight!.kg)} kg',
                ),
                onPressed: () => showAppSheet(context, (_) => _WeightSheet(d)),
              ),
              const SizedBox(width: double.infinity),
            ],
          ),
          Row(
            mainAxisAlignment: MainAxisAlignment.spaceEvenly,
            children: [
              Expanded(child: _Side(left)),
              _Ring(big: big, words: words, share: share, over: over),
              Expanded(child: _Side(right)),
            ],
          ),
          if (goal == null && d.tracking == 'kcal')
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Text(l.noGoal, style: context.small),
            ),
          if (d.balance != null) ...[
            const SizedBox(height: 12),
            for (final s in d.balance!.sections) _BalanceSection(s, d.day),
          ],
          if (showMacros) ...[
            const SizedBox(height: 16),
            Row(
              children: [
                for (final (i, m) in d.macros.indexed) ...[
                  if (i > 0) const SizedBox(width: 14),
                  Expanded(child: _Macro(m)),
                ],
              ],
            ),
          ],
          if (d.nutrition.isNotEmpty)
            Fold(title: l.nutritionDay, child: NutritionTable(d.nutrition)),
        ],
      ),
    );
  }
}

class _Side extends StatelessWidget {
  const _Side(this.value);
  final (String, String)? value;

  @override
  Widget build(BuildContext context) => value == null
      ? const SizedBox.shrink()
      : Column(
          children: [
            Text(value!.$1, style: context.text.titleMedium),
            Text(value!.$2, style: context.small),
          ],
        );
}

class _Ring extends StatelessWidget {
  const _Ring({
    required this.big,
    required this.words,
    required this.share,
    required this.over,
  });

  final String big, words;
  final double share;
  final bool over;

  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: 148,
    child: CustomPaint(
      painter: _RingPainter(
        share: share.isFinite ? share.clamp(0, 1) : 0,
        track: context.frisk.line,
        fill: over ? context.frisk.copper : context.colors.primary,
      ),
      child: Center(
        child: MergeSemantics(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              Text(big, style: context.text.headlineMedium),
              Text(words, style: context.small),
            ],
          ),
        ),
      ),
    ),
  );
}

class _RingPainter extends CustomPainter {
  _RingPainter({required this.share, required this.track, required this.fill});
  final double share;
  final Color track, fill;

  @override
  void paint(Canvas canvas, Size size) {
    const w = 11.0;
    final box = Offset.zero & size;
    final arc = box.deflate(w / 2);
    final p = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = w
      ..strokeCap = StrokeCap.round;
    canvas.drawArc(arc, 0, math.pi * 2, false, p..color = track);
    if (share > 0) {
      canvas.drawArc(
        arc,
        -math.pi / 2,
        math.pi * 2 * share,
        false,
        p..color = fill,
      );
    }
  }

  @override
  bool shouldRepaint(_RingPainter old) =>
      old.share != share || old.track != track || old.fill != fill;
}

class _Macro extends StatelessWidget {
  const _Macro(this.m);
  final MacroView m;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final (name, color) = switch (m.key) {
      'protein' => (l.protein, context.colors.primary),
      'carbs' => (l.carbs, context.frisk.carbs),
      _ => (l.fat, context.frisk.copper),
    };
    final goal = m.goal;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(name, style: context.small, overflow: TextOverflow.ellipsis),
        const SizedBox(height: 4),
        Meter(goal == null || goal == 0 ? 0 : m.grams / goal, color: color),
        const SizedBox(height: 4),
        Text(
          '${n0(m.grams)}${goal == null ? '' : '/${n0(goal)}'} g',
          style: context.text.labelLarge,
        ),
      ],
    );
  }
}

class _BalanceSection extends StatelessWidget {
  const _BalanceSection(this.s, this.day);
  final BalanceSection s;
  final String day;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Fold(
      title: switch (s.key) {
        'more' => l.balMore,
        'less' => l.balLess,
        _ => l.balNutrients,
      },
      trailing: l.ofMax(n0(s.score), n0(s.max)),
      share: s.max == 0 ? 0 : s.score / s.max,
      child: Column(
        children: [
          for (final b in s.bars)
            InkWell(
              borderRadius: BorderRadius.circular(8),
              onTap: () => openBar(
                context,
                day: day,
                bar: b,
                name: _barName(l, b).split(' (').first,
              ),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 9),
                child: Row(
                  children: [
                    Expanded(flex: 5, child: Text(_barName(l, b))),
                    Expanded(
                      flex: 4,
                      child: Meter(
                        b.target == 0
                            ? (b.value > 0 ? 1 : 0)
                            : b.value / b.target,
                        over: b.over,
                      ),
                    ),
                    SizedBox(
                      width: 84,
                      child: Text(
                        '${numText(b.value)}/${numText(b.target)}',
                        style: context.small,
                        textAlign: TextAlign.end,
                      ),
                    ),
                    Icon(
                      Icons.chevron_right,
                      size: 18,
                      color: context.frisk.muted,
                    ),
                  ],
                ),
              ),
            ),
        ],
      ),
    );
  }

  String _barName(L10n l, BalanceBar b) => switch (b.key) {
    'greens' => l.barGreens,
    'wholegrain' => l.barWholegrain,
    'nuts' => l.barNuts,
    'fish' => l.barFish,
    'legumes' => l.barLegumes,
    'sugar' => l.barSugar,
    'satfat' => l.barSatfat,
    'salt' => l.barSalt,
    'alcohol' => l.barAlcohol,
    'red_meat' => l.barRedMeat,
    _ => b.name,
  };
}

class _Meal extends StatelessWidget {
  const _Meal({required this.day, required this.meal});
  final DayView day;
  final MealView meal;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final points = day.tracking == 'points';
    String value(double? kcal, double pts) => [
      if (points) l.pointsValue(n0(pts)),
      if (day.showKcal || day.tracking == 'kcal')
        kcal == null ? '–' : l.kcalValue(n0(kcal)),
    ].join(' · ');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Heading(
          mealName(l, meal.key),
          trailing: Row(
            children: [
              if (meal.entries.isNotEmpty)
                Text(value(meal.kcal, meal.points), style: context.small),
              IconButton(
                icon: const Icon(Icons.add_circle_outline),
                color: context.colors.primary,
                tooltip: l.addTo(mealName(l, meal.key).toLowerCase()),
                onPressed: () => openLogSearch(context, day.day, meal.key),
              ),
            ],
          ),
        ),
        for (final e in meal.entries)
          InkWell(
            borderRadius: BorderRadius.circular(10),
            onTap: () => openEntry(context, day.day, e),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 9, horizontal: 4),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(e.complete ? e.title : '${e.title} *'),
                        if (e.kind != 'quick' || e.treat || e.changed)
                          Text(
                            [
                              if (e.kind != 'quick') entryAmount(l, e),
                              if (e.treat) l.treat,
                              if (e.changed) l.changed,
                            ].join(' · '),
                            style: context.small,
                          ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 12),
                  Text(value(e.kcal, e.points), style: context.text.labelLarge),
                ],
              ),
            ),
          ),
        const Divider(),
      ],
    );
  }
}

class _WeightSheet extends StatefulWidget {
  const _WeightSheet(this.d);
  final DayView d;

  @override
  State<_WeightSheet> createState() => _WeightSheetState();
}

class _WeightSheetState extends State<_WeightSheet> {
  late final bool _own = widget.d.weight?.day == widget.d.day;
  late final _kg = TextEditingController(
    text: _own ? numText(widget.d.weight!.kg) : '',
  );

  @override
  void dispose() {
    _kg.dispose();
    super.dispose();
  }

  Future<void> _save(double? kg) async {
    final ok = await change(
      context,
      () => core.setWeight(day: widget.d.day, kg: kg),
    );
    if (ok && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final last = widget.d.weight;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          l.weightOn(dayName(l, widget.d.day).toLowerCase()),
          style: context.text.titleLarge,
        ),
        if (last != null && !_own)
          Text(
            l.weightLast(numText(last.kg), shortDay(last.day)),
            style: context.small,
          ),
        const SizedBox(height: 14),
        NumberField(controller: _kg, label: l.kg, autofocus: true),
        const SizedBox(height: 14),
        ValueListenableBuilder(
          valueListenable: _kg,
          builder: (context, v, _) {
            final kg = core.readNumber(text: v.text);
            return FilledButton(
              onPressed: kg == null ? null : () => _save(kg),
              child: Text(l.save),
            );
          },
        ),
        if (_own)
          TextButton(onPressed: () => _save(null), child: Text(l.remove)),
      ],
    );
  }
}
