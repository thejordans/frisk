import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../tips/tips.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';

String sectionName(L10n l, String key) => switch (key) {
  'more' => l.balMore,
  'less' => l.balLess,
  _ => l.balNutrients,
};

/// What the day's summary is made of, in a window, so that the card stays as it is and
/// the meals where they are. Balans opens at `section`; else it is the nutrition alone.
Future<void> openDay(BuildContext context, DayView d, {String? section}) {
  final l = context.l10n;
  final balance = d.balance;
  if (balance == null) {
    return showAppSheet<void>(
      context,
      (_) => _Nutrition(d.day),
      title: l.nutrition,
      sub: l.nutritionDay,
      width: 560,
    );
  }
  return showAppSheet<void>(
    context,
    (_) => _Balance(d.day, section ?? balance.sections.first.key),
    title: '${l.balance} ${n0(balance.score)}',
    width: 560,
  );
}

/// The parts of Balans, one at a time.
class _Balance extends StatefulWidget {
  const _Balance(this.day, this.section);
  final String day, section;

  @override
  State<_Balance> createState() => _BalanceState();
}

class _BalanceState extends State<_Balance> {
  late String _at = widget.section;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<DayView>(
      load: () => core.dayView(day: widget.day),
      builder: (context, d) {
        final all = d.balance?.sections ?? const <BalanceSection>[];
        final s = all.where((s) => s.key == _at).firstOrNull;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Segmented<String>(
              value: _at,
              options: [for (final s in all) (s.key, sectionName(l, s.key))],
              onChanged: (k) => setState(() => _at = k),
            ),
            const SizedBox(height: 8),
            if (s != null)
              for (final b in s.bars)
                _BarRow(
                  b,
                  onTap: () => showAppSheet<void>(
                    context,
                    (_) => _BarStep(widget.day, b),
                    title: barName(l, b),
                    width: 560,
                  ),
                ),
            if (_at == 'nutrients' && d.nutrition != null)
              Hit(
                accent: true,
                goes: true,
                title: l.allNutrients,
                onTap: () => showAppSheet<void>(
                  context,
                  (_) => _Nutrition(widget.day),
                  title: l.allNutrients,
                  width: 560,
                ),
              ),
          ],
        );
      },
    );
  }
}

/// All the values of a day, against its goals where there are some.
class _Nutrition extends StatelessWidget {
  const _Nutrition(this.day);
  final String day;

  @override
  Widget build(BuildContext context) => Loader<DayView>(
    load: () => core.dayView(day: day),
    builder: (context, d) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (d.showKcal || d.tracking == 'kcal') ...[
          for (final m in d.macros) MacroBar(m),
          const SizedBox(height: 16),
        ],
        if (d.nutrition case final n?) NutritionTable(n, per: '', all: true),
      ],
    ),
  );
}

/// Protein, fat or carbohydrates of a day, against the goal.
class MacroBar extends StatelessWidget {
  const MacroBar(this.m, {super.key});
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
    return ThinBar(
      name: name,
      color: color,
      share: goal == null || goal == 0 ? 0 : m.grams / goal,
      value: '${n0(m.grams)}${goal == null ? '' : '/${n0(goal)}'} g',
    );
  }
}

/// A name and what it says, over a thin bar. With `onTap` it leads further in.
class ThinBar extends StatelessWidget {
  const ThinBar({
    super.key,
    required this.name,
    required this.share,
    required this.value,
    this.color,
    this.onTap,
  });
  final String name, value;
  final double share;
  final Color? color;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => Semantics(
    button: onTap != null,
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
                    padding: const EdgeInsets.only(left: 3),
                    child: Icon(
                      Ic.chevronRight,
                      size: 15,
                      color: context.frisk.muted,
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

/// One of the things Balans counts: its bar, what it says, and the way further in.
class _BarRow extends StatelessWidget {
  const _BarRow(this.b, {required this.onTap});
  final BalanceBar b;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return MergeSemantics(
      child: InkWell(
        onTap: onTap,
        child: Container(
          padding: const EdgeInsets.symmetric(vertical: 11),
          decoration: BoxDecoration(
            border: Border(bottom: BorderSide(color: context.frisk.line)),
          ),
          child: Row(
            spacing: 14,
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  spacing: 6,
                  children: [
                    Text(barName(l, b), style: context.text.labelLarge),
                    _Measured(b),
                  ],
                ),
              ),
              Icon(Ic.chevronRight, size: 18, color: context.frisk.muted),
            ],
          ),
        ),
      ),
    );
  }
}

/// A bar, or the last seven days, and the words under it.
class _Measured extends StatelessWidget {
  const _Measured(this.b);
  final BalanceBar b;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 6,
    children: [
      b.days.isNotEmpty
          ? _Days(b.days, limit: b.limit)
          : Meter(
              b.key == 'alcohol' && b.target == 0
                  ? b.value / 24
                  : b.target == 0
                  ? 1
                  : b.value / b.target,
              over: b.over,
            ),
      Text(
        _value(context.l10n, b),
        style: context.small.copyWith(
          color: b.over ? context.frisk.copper : null,
        ),
      ),
    ],
  );
}

/// One step in: how it stands, what would fill it, and why it is there.
class _BarStep extends StatelessWidget {
  const _BarStep(this.day, this.b);
  final String day;
  final BalanceBar b;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 18,
    children: [
      _Measured(b),
      BarMore(day: day, bar: b),
    ],
  );
}

String barName(L10n l, BalanceBar b) => switch (b.key) {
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
