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
import 'weight_form.dart';

/// The day the log shows: what "Logga" logs to.
final logDay = ValueNotifier(today());

/// "Logga": food to the day shown and the meal by the clock, or the weight.
Future<void> logFood(BuildContext context) => openLogSearch(
  context,
  logDay.value,
  core.mealAt(hour: DateTime.now().hour),
  all: true,
);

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
                title: l.navLog,
                action: PageAction(l.logIt, () => logFood(context)),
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
                  _Summary(d),
                  for (final m in d.meals) _Meal(day: d, meal: m),
                  if (d.weight case final w? when w.day == d.day) _Weighed(w),
                ],
              ),
            );
    },
  );
}

/// Which of Logg's two pages this is.
class LogHead extends StatelessWidget {
  const LogHead({super.key});

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final tab = Frame.instance.tabs[Part.log]!;
    return Padding(
      padding: const EdgeInsets.only(bottom: 10),
      child: Align(
        alignment: Alignment.centerLeft,
        child: PageTabs(
          names: [l.viewDay, l.trends],
          at: tab.value,
          onTap: (t) => tab.value = t,
        ),
      ),
    );
  }
}

/// The day's weight, under its meals; a tap changes it.
class _Weighed extends StatelessWidget {
  const _Weighed(this.w);
  final WeightView w;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Padding(
      padding: const EdgeInsets.only(top: 22),
      child: Hit(
        icon: Ic.scale,
        title: l.weightTab,
        value: '${numText(w.kg)} kg',
        onTap: () => showAppSheet<void>(
          context,
          (_) => WeightForm(w.day),
          title: l.weightOn(longDay(l, w.day).toLowerCase()),
          width: 400,
        ),
      ),
    );
  }
}

/// How the day stands, no higher than it needs to be: the ring, and beside it what it is
/// made of. A bar of Balans opens to what is in it.
class _Summary extends StatefulWidget {
  const _Summary(this.d);
  final DayView d;

  @override
  State<_Summary> createState() => _SummaryState();
}

class _SummaryState extends State<_Summary> {
  final _open = <String>{};

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final d = widget.d;
    final goal = d.goalKcal;
    final balance = d.balance;
    final kcal = goal == null
        ? l.kcalValue(n0(d.kcal))
        : l.ofKcal(n0(d.kcal), n0(goal));
    // what the ring says: its number, words, share, whether over, and the line beside it
    final (big, words, share, over, line) = switch (d.tracking) {
      'points' => (
        n0((d.pointsBudget - d.points).abs()),
        d.points > d.pointsBudget ? l.pointsOver : l.pointsLeft,
        d.points / d.pointsBudget,
        d.points > d.pointsBudget,
        [
          l.ofPoints(n0(d.points), n0(d.pointsBudget)),
          if (d.showKcal) kcal,
        ].join(' · '),
      ),
      'balance' => (
        n0(balance?.score ?? 0),
        l.balance,
        (balance?.score ?? 0) / 100,
        false,
        d.showKcal ? kcal : null,
      ),
      _ when goal != null => (
        n0((goal - d.kcal).abs()),
        d.kcal > goal ? l.kcalOver : l.kcalLeft,
        d.kcal / goal,
        d.kcal > goal,
        kcal,
      ),
      _ => (n0(d.kcal), l.kcal, 0.0, false, null),
    };
    final macros = [for (final m in d.macros) _macro(l, m)];
    return Panel(
      padding: const EdgeInsets.fromLTRB(16, 16, 16, 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            spacing: 18,
            children: [
              _Ring(
                big: big,
                words: words,
                share: share,
                over: over,
                onTap: balance == null ? null : () => openAdvice(context),
              ),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: 2,
                  children: [
                    if (line != null)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 4),
                        child: Text(
                          line,
                          style: context.even(
                            context.text.titleSmall!.copyWith(fontSize: 15),
                          ),
                        ),
                      ),
                    if (balance != null)
                      for (final s in balance.sections)
                        _Bar(
                          name: sectionName(l, s.key),
                          share: s.max == 0 ? 0 : s.score / s.max,
                          value: '${n0(s.score)}/${n0(s.max)}',
                          open: _open.contains(s.key),
                          onTap: () => setState(
                            () => _open.contains(s.key)
                                ? _open.remove(s.key)
                                : _open.add(s.key),
                          ),
                        )
                    else
                      ...macros,
                  ],
                ),
              ),
            ],
          ),
          if (balance != null)
            for (final s in balance.sections)
              if (_open.contains(s.key))
                Padding(
                  padding: const EdgeInsets.only(top: 12),
                  child: _BalanceSection(s, d.day),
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
            const SizedBox(height: 4),
            Fold(
              size: FoldSize.small,
              title: l.nutrition,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (balance != null && d.showKcal) ...[
                    ...macros,
                    const SizedBox(height: 16),
                  ],
                  NutritionTable(d.nutrition!, per: l.nutritionDay),
                ],
              ),
            ),
          ] else
            const SizedBox(height: 8),
        ],
      ),
    );
  }

  Widget _macro(L10n l, MacroView m) {
    final (name, color) = switch (m.key) {
      'protein' => (l.protein, context.frisk.protein),
      'carbs' => (l.carbs, context.frisk.carbs),
      _ => (l.fat, context.frisk.fat),
    };
    final goal = m.goal;
    return _Bar(
      name: name,
      color: color,
      share: goal == null || goal == 0 ? 0 : m.grams / goal,
      value: '${n0(m.grams)}${goal == null ? '' : '/${n0(goal)}'} g',
    );
  }
}

/// A name and what it says, over a thin bar.
class _Bar extends StatelessWidget {
  const _Bar({
    required this.name,
    required this.share,
    required this.value,
    this.color,
    this.open = false,
    this.onTap,
  });
  final String name, value;
  final double share;
  final Color? color;

  /// It has more to show, and whether that shows.
  final bool open;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => Semantics(
    button: onTap != null,
    expanded: onTap == null ? null : open,
    child: InkWell(
      borderRadius: BorderRadius.circular(8),
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: 5),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 5,
          children: [
            Row(
              children: [
                Expanded(
                  child: Text(
                    name,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: context.text.labelMedium!.copyWith(fontSize: 14),
                  ),
                ),
                const SizedBox(width: 6),
                Text(value, style: context.even(context.small)),
                if (onTap != null)
                  Padding(
                    padding: const EdgeInsets.only(left: 4),
                    child: AnimatedRotation(
                      turns: open ? 0.5 : 0,
                      duration: const Duration(milliseconds: 150),
                      child: Icon(
                        Ic.chevronDown,
                        size: 15,
                        color: context.frisk.muted,
                      ),
                    ),
                  ),
              ],
            ),
            Meter(share, color: color),
          ],
        ),
      ),
    ),
  );
}

class _Ring extends StatelessWidget {
  const _Ring({
    required this.big,
    required this.words,
    required this.share,
    required this.over,
    this.onTap,
  });

  /// Says how it is counted: a small i after the words.
  final VoidCallback? onTap;
  final String big, words;
  final double share;
  final bool over;

  @override
  Widget build(BuildContext context) => SizedBox.square(
    dimension: 116,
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
                  context.text.titleSmall!.copyWith(fontSize: 28, height: 1.05),
                ),
              ),
              if (onTap == null)
                Text(words, style: context.small)
              else
                Tooltip(
                  message: context.l10n.aboutBalance,
                  child: InkWell(
                    borderRadius: BorderRadius.circular(8),
                    onTap: onTap,
                    child: Padding(
                      padding: const EdgeInsets.all(4),
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        spacing: 4,
                        children: [
                          Text(words, style: context.small),
                          Icon(Ic.info, size: 14, color: context.frisk.muted),
                        ],
                      ),
                    ),
                  ),
                ),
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

/// A name, its bar and what it says: beside each other, or on a phone the words under
/// the bar.
class _BarHead extends StatelessWidget {
  const _BarHead({
    required this.name,
    required this.bar,
    required this.value,
    this.over = false,
  });
  final String name, value;
  final Widget bar;
  final bool over;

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
        padding: const EdgeInsets.symmetric(vertical: 7),
        child: Row(
          children: [
            SizedBox(
              width: narrow ? 112 : 140,
              child: Text(
                name,
                style: context.text.labelMedium!.copyWith(fontSize: 14),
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

String sectionName(L10n l, String key) => switch (key) {
  'more' => l.balMore,
  'less' => l.balLess,
  _ => l.balNutrients,
};

/// What one of the bars of Balans is made of.
class _BalanceSection extends StatelessWidget {
  const _BalanceSection(this.s, this.day);
  final BalanceSection s;
  final String day;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Kicker(sectionName(l, s.key)),
        for (final b in s.bars)
          Fold(
            key: ValueKey('$day ${b.key}'),
            head: _BarHead(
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
