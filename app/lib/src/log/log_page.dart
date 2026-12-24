import 'dart:math' as math;

import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../profile/copies.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../tips/tips.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';
import 'calendar.dart';
import 'log_sheet.dart';
import 'trends_page.dart';

/// The day the log shows: what "Logga mat" in the menu logs to.
final logDay = ValueNotifier(today());

/// "Logga mat", from the menu or the button: to the day shown, the meal by the clock.
Future<void> logFood([BuildContext? from]) async {
  final context = from ?? Frame.instance.navigator.currentContext;
  if (context == null) return;
  await openLogSearch(
    context,
    logDay.value,
    core.mealAt(hour: DateTime.now().hour),
  );
}

/// Asks for the weight on a day.
Future<void> weigh(BuildContext context, String day) async {
  final d = await core.dayView(day: day);
  if (!context.mounted) return;
  final l = context.l10n;
  await showAppSheet<void>(
    context,
    (_) => _WeightSheet(d),
    title: l.weightOn(longDay(l, day).toLowerCase()),
    width: 400,
  );
}

/// Logg: a day's meals and how it stands against the goals, or Trender.
class LogPage extends StatefulWidget {
  const LogPage({super.key});

  @override
  State<LogPage> createState() => _LogPageState();
}

class _LogPageState extends State<LogPage> with WidgetsBindingObserver {
  /// The date when the day was picked: left open overnight, today's page moves on.
  String _asOf = today();

  String get _day => logDay.value;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    logDay.addListener(_changed);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    logDay.removeListener(_changed);
    super.dispose();
  }

  void _changed() => setState(() => _asOf = today());

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed || _asOf == today()) return;
    if (_day == _asOf) {
      logDay.value = today();
    } else {
      _changed();
    }
  }

  void _move(int days) =>
      logDay.value = dayText(dayOf(_day).add(Duration(days: days)));

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: Frame.instance.tabs[Part.log]!,
    builder: (context, tab, _) {
      final l = context.l10n;
      return tab == 1
          ? TrendsPage(
              onDay: (d) {
                logDay.value = d;
                Frame.instance.tabs[Part.log]!.value = 0;
              },
            )
          : Loader<DayView>(
              watch: _day,
              load: () => core.dayView(day: _day),
              builder: (context, d) => AppPage(
                part: Part.log,
                maxWidth: 640,
                tools: [
                  PageTool(
                    Ic.scale,
                    l.addWeight,
                    () => weigh(context, d.day),
                    inMenu: true,
                  ),
                ],
                wide: const [],
                action: PageAction(l.logFood, () => logFood(context)),
                head: [
                  const LogHead(),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.spaceBetween,
                    children: [
                      IconButton(
                        icon: const Icon(Ic.chevronLeft),
                        tooltip: l.previousDay,
                        onPressed: () => _move(-1),
                      ),
                      Expanded(
                        child: CalendarButton(
                          label: longDay(l, _day),
                          from: _day,
                          to: _day,
                          onDay: (d) => logDay.value = d,
                        ),
                      ),
                      IconButton(
                        icon: const Icon(Ic.chevronRight),
                        tooltip: l.nextDay,
                        onPressed: _day.compareTo(today()) >= 0
                            ? null
                            : () => _move(1),
                      ),
                    ],
                  ),
                  const SizedBox(height: 10),
                ],
                children: [
                  if (_day == today()) const CopyReminder(),
                  Align(
                    alignment: Alignment.centerLeft,
                    child: _WeightChip(d, onTap: () => weigh(context, d.day)),
                  ),
                  const SizedBox(height: 12),
                  _Summary(d),
                  for (final m in d.meals) _Meal(day: d, meal: m),
                ],
              ),
            );
    },
  );
}

/// "Logg", and which of its two pages this is.
class LogHead extends StatelessWidget {
  const LogHead({super.key});

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final tab = Frame.instance.tabs[Part.log]!;
    return Padding(
      padding: const EdgeInsets.only(bottom: 14),
      child: Row(
        children: [
          Expanded(child: PageTitle(l.navLog)),
          Segmented<int>(
            value: tab.value,
            options: [(0, l.viewDay), (1, l.trends)],
            onChanged: (t) => tab.value = t,
          ),
        ],
      ),
    );
  }
}

/// The day's weight, or a way to add it.
class _WeightChip extends StatelessWidget {
  const _WeightChip(this.d, {required this.onTap});
  final DayView d;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final w = d.weight;
    final own = w != null && w.day == d.day;
    return OutlinedButton(
      onPressed: onTap,
      style: OutlinedButton.styleFrom(
        foregroundColor: context.colors.onSurface,
        backgroundColor: context.frisk.soft,
        side: BorderSide(color: context.frisk.line),
        textStyle: context.text.bodyMedium,
        padding: const EdgeInsets.symmetric(horizontal: 16),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 8,
        children: [
          Icon(Ic.scale, size: 19, color: context.colors.primary),
          Text(
            own ? '${numText(w.kg)} kg' : context.l10n.addWeight,
            style: own ? const TextStyle(fontWeight: FontWeight.w700) : null,
          ),
          Icon(own ? Ic.edit : Ic.plus, size: 16, color: context.frisk.muted),
        ],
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
    final balance = d.balance;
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
        n0(balance?.score ?? 0),
        l.balance,
        (balance?.score ?? 0) / 100,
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
    return Panel(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(child: _Side(left)),
              _Ring(big: big, words: words, share: share, over: over),
              Expanded(child: _Side(right)),
            ],
          ),
          if (balance != null) ...[
            const SizedBox(height: 18),
            for (final s in balance.sections) _BalanceSection(s, d.day),
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton(
                style: TextButton.styleFrom(
                  padding: EdgeInsets.zero,
                  textStyle: context.small.copyWith(
                    fontWeight: FontWeight.w700,
                    decoration: TextDecoration.underline,
                  ),
                ),
                onPressed: () => openAdvice(context),
                child: Text('${l.basedOnAdvice} →'),
              ),
            ),
          ],
          if (d.tracking == 'points' && d.showKcal)
            Padding(
              padding: const EdgeInsets.only(top: 6),
              child: Text(
                goal == null
                    ? l.kcalValue(n0(d.kcal))
                    : '${l.ofMax(n0(d.kcal), n0(goal))} kcal',
                style: context.small,
                textAlign: TextAlign.center,
              ),
            ),
          if (d.tracking == 'kcal' || d.showKcal)
            Padding(
              padding: const EdgeInsets.only(top: 14),
              child: Row(
                spacing: 8,
                children: [
                  for (final m in d.macros) Expanded(child: _Macro(m)),
                ],
              ),
            ),
          if (goal == null && d.tracking != 'balance')
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton(
                style: TextButton.styleFrom(padding: EdgeInsets.zero),
                onPressed: () => Frame.instance.go(Part.profile),
                child: Text('${l.noGoal} →'),
              ),
            ),
          if (d.partly)
            Padding(
              padding: const EdgeInsets.only(top: 10),
              child: Text(l.partly, style: context.small),
            ),
          if (d.nutrition != null) ...[
            const SizedBox(height: 8),
            Fold(
              size: FoldSize.small,
              title: l.nutrition,
              child: NutritionTable(d.nutrition!, per: l.nutritionDay),
            ),
          ],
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
            Text(
              value!.$1,
              style: context.even(
                context.text.titleSmall!.copyWith(fontSize: 20),
              ),
            ),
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
    dimension: math.min(190, MediaQuery.sizeOf(context).width * 0.44),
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
              Text(
                big,
                style: context.even(
                  context.text.titleSmall!.copyWith(
                    fontSize: (MediaQuery.sizeOf(context).width * 0.08).clamp(
                      30,
                      40,
                    ),
                    height: 1.05,
                  ),
                ),
              ),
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
    final w = size.width * 0.072;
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

/// Protein, fat or carbs in a card of its own, in its colour.
class _Macro extends StatelessWidget {
  const _Macro(this.m);
  final MacroView m;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final (name, color) = switch (m.key) {
      'protein' => (l.protein, context.frisk.protein),
      'carbs' => (l.carbs, context.frisk.carbs),
      _ => (l.fat, context.frisk.fat),
    };
    final goal = m.goal;
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 12),
      decoration: BoxDecoration(
        color: context.frisk.surface,
        borderRadius: radius,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [
          Row(
            spacing: 6,
            children: [
              Dot(color),
              Expanded(
                // as high for a long name, so the three cards stay alike
                child: SizedBox(
                  height: MediaQuery.textScalerOf(context).scale(19),
                  child: FittedBox(
                    fit: BoxFit.scaleDown,
                    alignment: Alignment.centerLeft,
                    child: Text(
                      name,
                      style: context.text.labelMedium!.copyWith(fontSize: 14),
                    ),
                  ),
                ),
              ),
            ],
          ),
          Meter(goal == null || goal == 0 ? 0 : m.grams / goal, color: color),
          Text(
            '${n0(m.grams)}${goal == null ? '' : '/${n0(goal)}'} g',
            style: context.even(context.text.titleSmall!),
          ),
        ],
      ),
    );
  }
}

/// A name, its bar and what it says: beside each other, or on a phone the words under
/// the bar.
class _BarHead extends StatelessWidget {
  const _BarHead({
    required this.name,
    required this.bar,
    required this.value,
    this.small = false,
    this.over = false,
  });
  final String name, value;
  final Widget bar;
  final bool small, over;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final narrow = box.maxWidth < 430;
      final words = Text(
        value,
        style: context.small.copyWith(
          color: over ? context.frisk.copper : null,
        ),
        textAlign: narrow ? TextAlign.start : TextAlign.end,
      );
      return Padding(
        padding: EdgeInsets.symmetric(vertical: small ? 7 : 9),
        child: Row(
          children: [
            SizedBox(
              width: narrow
                  ? (small ? 112 : 114)
                  : small
                  ? 140
                  : 130,
              child: Text(
                name,
                style: context.text.labelMedium!.copyWith(
                  fontSize: small ? 14 : 15,
                ),
              ),
            ),
            const SizedBox(width: 10),
            if (narrow)
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: 5,
                  children: [bar, words],
                ),
              )
            else ...[
              Expanded(child: bar),
              const SizedBox(width: 10),
              ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 210),
                child: words,
              ),
            ],
          ],
        ),
      );
    },
  );
}

class _BalanceSection extends StatelessWidget {
  const _BalanceSection(this.s, this.day);
  final BalanceSection s;
  final String day;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Fold(
      head: _BarHead(
        name: switch (s.key) {
          'more' => l.balMore,
          'less' => l.balLess,
          _ => l.balNutrients,
        },
        bar: Meter(s.max == 0 ? 0 : s.score / s.max),
        value: l.ofMax(n0(s.score), n0(s.max)),
      ),
      child: Container(
        padding: const EdgeInsets.only(left: 10),
        decoration: BoxDecoration(
          border: Border(left: BorderSide(color: context.frisk.line, width: 2)),
        ),
        child: Column(
          children: [
            for (final b in s.bars)
              Fold(
                key: ValueKey('$day ${b.key}'),
                head: _BarHead(
                  small: true,
                  name: _name(l, b),
                  over: b.over,
                  bar: b.days.isNotEmpty
                      ? _Days(b.days, limit: b.limit)
                      : Meter(
                          b.key == 'alcohol' && b.target == 0
                              ? b.value / 24
                              : b.target == 0
                              ? 1
                              : b.value / b.target,
                          over: b.over,
                        ),
                  value: _value(l, b),
                ),
                child: BarMore(day: day, bar: b),
              ),
          ],
        ),
      ),
    );
  }

  String _name(L10n l, BalanceBar b) => switch (b.key) {
    'greens' => l.barGreensLong,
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

  String _value(L10n l, BalanceBar b) {
    final (v, t) = (numText(b.value), numText(b.target));
    return switch (b.key) {
      'fish' || 'legumes' => l.barDaysWeek(v, t),
      'alcohol' when b.target == 0 => l.barAlcoholNone(v),
      'red_meat' when (b.processed ?? 0) > 0 => l.barAteWeekMeat(
        v,
        n0(b.processed!),
        t,
      ),
      'red_meat' => l.barAteWeek(v, t),
      _ when b.limit => l.barAtMost(v, t),
      _ => l.barAmount(v, t, b.unit),
    };
  }
}

/// The last seven days, those with it filled.
class _Days extends StatelessWidget {
  const _Days(this.days, {required this.limit});
  final List<BarDay> days;
  final bool limit;

  @override
  Widget build(BuildContext context) => Row(
    spacing: 4,
    children: [
      for (final d in days)
        Flexible(
          child: Container(
            constraints: const BoxConstraints(maxWidth: 26),
            height: 22,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: !d.had
                  ? context.frisk.line
                  : limit
                  ? context.frisk.copper
                  : context.colors.primary,
              borderRadius: BorderRadius.circular(6),
            ),
            child: Text(
              DateFormat('EEEEE').format(dayOf(d.day)).toUpperCase(),
              style: context.small.copyWith(
                fontSize: 11,
                height: 1,
                fontWeight: FontWeight.w600,
                color: d.had ? context.colors.onPrimary : null,
              ),
            ),
          ),
        ),
    ],
  );
}

class _Meal extends StatelessWidget {
  const _Meal({required this.day, required this.meal});
  final DayView day;
  final MealView meal;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final points = day.tracking == 'points';
    final kcal = day.showKcal || day.tracking == 'kcal';
    return Padding(
      padding: const EdgeInsets.only(top: 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            spacing: 10,
            children: [
              Semantics(
                header: true,
                child: Text(
                  mealName(l, meal.key),
                  style: context.text.titleMedium!.copyWith(fontSize: 19),
                ),
              ),
              if (meal.entries.isNotEmpty)
                Flexible(
                  child: Text(
                    [
                      if (points) l.pointsValue(n0(meal.points)),
                      if (kcal) l.kcalValue(n0(meal.kcal)),
                    ].join(' · '),
                    style: context.small.copyWith(fontWeight: FontWeight.w600),
                  ),
                ),
              IconButton(
                icon: const Icon(Ic.plus),
                tooltip: l.addTo(mealName(l, meal.key).toLowerCase()),
                onPressed: () => openLogSearch(context, day.day, meal.key),
              ),
            ],
          ),
          if (meal.entries.isNotEmpty) const Divider(height: 1),
          for (final e in meal.entries) _Entry(day, e),
        ],
      ),
    );
  }
}

class _Entry extends StatelessWidget {
  const _Entry(this.day, this.e);
  final DayView day;
  final EntryView e;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final kcal = e.kcal == null ? '–' : n0(e.kcal!);
    final amount = [
      if (e.kind != 'quick') entryAmount(l, e),
      if (e.changed) l.changed,
    ].join(' · ');
    return InkWell(
      onTap: () => openEntry(context, day.day, e),
      child: Container(
        padding: const EdgeInsets.symmetric(vertical: 12, horizontal: 2),
        decoration: BoxDecoration(
          border: Border(bottom: BorderSide(color: context.frisk.line)),
        ),
        child: Row(
          children: [
            Expanded(
              child: Row(
                spacing: 6,
                children: [
                  Flexible(
                    child: Text(
                      e.complete ? e.title : '${e.title} *',
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ),
                  if (e.treat) Mark(l.treat, treat: true),
                ],
              ),
            ),
            const SizedBox(width: 10),
            if (amount.isNotEmpty) Text(amount, style: context.small),
            if (day.tracking == 'balance' && e.colors.isNotEmpty) ...[
              const SizedBox(width: 8),
              ColorDots(e.colors),
            ],
            const SizedBox(width: 10),
            ConstrainedBox(
              constraints: const BoxConstraints(minWidth: 34),
              child: Text.rich(
                TextSpan(
                  text: switch (day.tracking) {
                    'points' => l.pointsValue(n0(e.points)),
                    _ when day.showKcal || day.tracking == 'kcal' => kcal,
                    _ => '',
                  },
                  children: [
                    if (day.tracking == 'points' && day.showKcal)
                      TextSpan(text: ' · $kcal', style: context.small),
                  ],
                ),
                textAlign: TextAlign.end,
                style: context.even(
                  context.text.titleSmall!.copyWith(fontSize: 16),
                ),
              ),
            ),
          ],
        ),
      ),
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
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (last != null && !_own) ...[
          Text(
            l.weightLast(numText(last.kg), shortDay(last.day)),
            style: context.small,
          ),
          const SizedBox(height: 14),
        ],
        NumberField(
          controller: _kg,
          label: l.kilo,
          autofocus: true,
          hint: last == null ? null : numText(last.kg),
        ),
        ValueListenableBuilder(
          valueListenable: _kg,
          builder: (context, v, _) {
            final kg = core.readNumber(text: v.text);
            return SheetActions(
              main: FilledButton(
                onPressed: kg == null ? null : () => _save(kg),
                child: Text(l.save),
              ),
              onRemove: _own ? () => _save(null) : null,
            );
          },
        ),
      ],
    );
  }
}
