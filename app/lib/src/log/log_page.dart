import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../profile/copies.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../tips/tips.dart';
import '../training/session_page.dart';
import '../training/set_form.dart' show effortName;
import '../training/training_trends.dart';
import '../ui/widgets.dart';
import 'calendar.dart';
import 'day_sheet.dart';
import 'log_sheet.dart';
import 'trends_page.dart';
import 'body_form.dart';

/// The day the log shows: what "Logga" logs to.
final logDay = ValueNotifier(today());

/// "Logga": food to the day shown and the meal by the clock, training, or what is measured
/// (then for today): `first`.
Future<void> logFood(BuildContext context, {Loggable first = Loggable.food}) =>
    openLogSearch(
      context,
      first == Loggable.body ? today() : logDay.value,
      core.mealAt(hour: DateTime.now().hour),
      first: first,
    );

/// Logg: a day's meals and how it stands against the goals, Trender, or Kropp.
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
                  _Training(d),
                  _Measured(d),
                ],
              ),
            );
    },
  );
}

/// Which of Logg's pages this is.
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

/// What was trained on the day, after its meals and as one of them.
class _Training extends StatelessWidget {
  const _Training(this.d);
  final DayView d;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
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
                  l.navTraining,
                  style: context.text.titleMedium!.copyWith(fontSize: 19),
                ),
              ),
              IconButton(
                icon: const Icon(Ic.plus),
                tooltip: l.logTraining,
                onPressed: () => logFood(context, first: Loggable.training),
              ),
            ],
          ),
          if (d.training.isNotEmpty) const Divider(height: 1),
          for (final s in d.training)
            Hit(
              title: s.title,
              detail: [
                if (s.sets > 0) l.nSets(s.sets),
                ?s.distance,
                if (s.kcal != null) l.aboutKcal(n0(s.kcal!)),
                if (s.effort != null) effortName(l, s.effort!).toLowerCase(),
              ].join(' · '),
              value: durationText(l, s.minutes),
              goes: true,
              onTap: () => openSession(context, s.id),
            ),
        ],
      ),
    );
  }
}

/// What was weighed and measured on the day, under its meals; a tap changes it.
class _Measured extends StatelessWidget {
  const _Measured(this.d);
  final DayView d;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final w = d.weight;
    final own = w != null && w.day == d.day;
    if (!own && d.measured.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: const EdgeInsets.only(top: 22),
      child: Hit(
        icon: Ic.scale,
        goes: true,
        title: l.bodyTab,
        value: [
          if (own) '${numText(w.kg)} kg',
          for (final m in d.measured.take(own ? 1 : 2))
            '${measureName(l, m.key).toLowerCase()} ${numText(m.value)}',
          if (d.measured.length > (own ? 1 : 2)) '…',
        ].join(' · '),
        onTap: () => openBody(context, d.day),
      ),
    );
  }
}

/// How the day stands: the ring, and beside it what it is made of. Always the same height;
/// what is in a bar opens in a window (`openDay`).
class _Summary extends StatelessWidget {
  const _Summary(this.d);
  final DayView d;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final goal = d.goalKcal;
    final balance = d.balance;
    // without Balans all of the card leads to the nutrition, when there is some
    final open = balance == null && d.nutrition != null
        ? () => openDay(context, d)
        : null;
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
    return Panel(
      padding: EdgeInsets.zero,
      child: InkWell(
        borderRadius: radius,
        onTap: open,
        child: Padding(
          padding: const EdgeInsets.all(16),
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
                    onTap: balance == null ? null : () => _about(context),
                  ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: 2,
                      children: [
                        if (line != null || open != null)
                          Padding(
                            padding: const EdgeInsets.only(bottom: 4),
                            child: Row(
                              children: [
                                Expanded(
                                  child: Text(
                                    line ?? l.nutrition,
                                    style: context.even(
                                      context.text.titleSmall!.copyWith(
                                        fontSize: 15,
                                      ),
                                    ),
                                  ),
                                ),
                                if (open != null)
                                  Icon(
                                    Ic.chevronRight,
                                    size: 16,
                                    color: context.frisk.muted,
                                  ),
                              ],
                            ),
                          ),
                        if (balance != null)
                          for (final s in balance.sections)
                            ThinBar(
                              name: sectionName(l, s.key),
                              share: s.max == 0 ? 0 : s.score / s.max,
                              value: '${n0(s.score)}/${n0(s.max)}',
                              onTap: () => openDay(context, d, section: s.key),
                            )
                        else
                          for (final m in d.macros) MacroBar(m),
                      ],
                    ),
                  ),
                ],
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
              if (d.trainingWeek case final w?) ...[
                const SizedBox(height: 14),
                const Divider(height: 1),
                const SizedBox(height: 10),
                WeekBars(w),
              ],
            ],
          ),
        ),
      ),
    );
  }

  /// The small i at Balans.
  void _about(BuildContext context) {
    final l = context.l10n;
    showInfo(
      context,
      l.aboutBalance,
      l.trackBalanceHelp,
      more: Align(
        alignment: Alignment.centerLeft,
        child: Builder(
          builder: (context) => TextButton(
            style: TextButton.styleFrom(padding: EdgeInsets.zero),
            onPressed: () => leaveFor(context, openAdvice),
            child: Text('${l.adviceTitle} →'),
          ),
        ),
      ),
    );
  }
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
