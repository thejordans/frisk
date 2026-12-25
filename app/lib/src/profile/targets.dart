import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

String _name(L10n l, TargetRow r) => switch (r.key) {
  'greens' => l.tGreens,
  'colors' => l.tColors,
  'plants' => l.tPlants,
  'wholegrain' => l.barWholegrain,
  'nuts' => l.barNuts,
  'fish' => l.tFish,
  'legumes' => l.tLegumes,
  'sugarPct' => l.barSugar,
  'satfatPct' => l.barSatfat,
  'salt' => l.barSalt,
  'alcohol' => l.barAlcohol,
  'redMeat' => l.tRedMeat,
  'points' => l.pointsBudget,
  _ => r.name,
};

NumberFormat get _number => NumberFormat('#,##0.##');

/// "500 g om dagen", "3 dagar i veckan"
String _amount(L10n l, TargetRow r, double v) {
  final n = [_number.format(v), if (r.unit.isNotEmpty) r.unit].join(' ');
  return switch (r.key) {
    'fish' || 'legumes' => l.daysAWeek(v.round()),
    'plants' || 'redMeat' => l.perWeekAmount(n),
    'sugarPct' || 'satfatPct' => l.ofEnergy(n),
    'points' => l.pointsADay(n),
    _ => l.perDayAmount(n),
  };
}

/// What stands after a target's field.
String _unit(L10n l, TargetRow r) => switch (r.key) {
  'fish' || 'legumes' => l.daysAWeek(2).replaceFirst('2 ', ''),
  'plants' => l.perWeekShort,
  'redMeat' => '${r.unit} ${l.perWeekShort}',
  'points' => l.perDayShort,
  _ => r.unit,
};

/// "1 eget", or that all are as suggested.
Future<String> targetsLine(L10n l) async {
  final t = await core.targetChoices(day: today());
  final own = t.groups.expand((g) => g.rows).where((r) => r.own).length;
  return own == 0 ? l.targetsAsSuggested : l.ownTargets(own);
}

/// The points to spend a day.
class PointsTarget extends StatelessWidget {
  const PointsTarget({super.key});

  @override
  Widget build(BuildContext context) => Loader<TargetChoices>(
    loading: const SizedBox(height: 60),
    load: () => core.targetChoices(day: today()),
    builder: (context, t) => _Row(t.points),
  );
}

/// What Balans counts against, all of it.
class BalanceTargets extends StatelessWidget {
  const BalanceTargets({super.key});

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<TargetChoices>(
      loading: const SizedBox(height: 400),
      load: () => core.targetChoices(day: today()),
      builder: (context, t) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Why(l.targetsShort, title: l.targetsTitle, more: l.targetsHelp),
          for (final g in t.groups) ...[
            Heading(switch (g.key) {
              'more' => l.balMore,
              'less' => l.balLess,
              _ => l.balNutrients,
            }),
            if (g.key != 'more')
              Text(
                g.key == 'less' ? l.targetsLessHelp : l.targetsNutrientsHelp,
                style: context.small,
              ),
            for (final r in g.rows) _Row(r, key: ValueKey(r.key)),
          ],
          if (t.groups.any((g) => g.rows.any((r) => r.own)))
            Padding(
              padding: const EdgeInsets.only(top: 16),
              child: Align(
                alignment: Alignment.centerLeft,
                child: OutlinedButton.icon(
                  onPressed: () async {
                    if (await confirm(
                          context,
                          l.targetsResetSure,
                          yes: l.targetsResetYes,
                        ) &&
                        context.mounted) {
                      await change(context, core.resetTargets);
                    }
                  },
                  icon: const Icon(Ic.undo),
                  label: Text(l.targetsReset),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

/// A target: its suggestion, a field for one's own, and back to the suggestion.
class _Row extends StatefulWidget {
  const _Row(this.r, {super.key});
  final TargetRow r;

  @override
  State<_Row> createState() => _RowState();
}

class _RowState extends State<_Row> {
  late final _c = TextEditingController(text: numText(widget.r.value));
  bool _wrong = false;

  @override
  void didUpdateWidget(_Row old) {
    super.didUpdateWidget(old);
    if (old.r.value != widget.r.value) {
      _c.text = numText(widget.r.value);
      _wrong = false;
    }
  }

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  Future<void> _set(double? v) => change(
    context,
    () => core.setTarget(key: widget.r.key, value: v, day: today()),
  );

  /// Saved when leaving the field.
  void _left() {
    final r = widget.r;
    if (_c.text == numText(r.value)) return;
    final v = core.readNumber(text: _c.text);
    if (_c.text.trim().isEmpty) {
      _set(null);
    } else if (v == null || v < r.min || v > r.max) {
      setState(() => _wrong = true);
    } else {
      setState(() => _wrong = false);
      _set(v);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final r = widget.r;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 7),
      child: Row(
        spacing: 8,
        children: [
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(_name(l, r), style: context.text.labelLarge),
                Text(
                  _wrong
                      ? l.targetRange(
                          _number.format(r.min),
                          _number.format(r.max),
                        )
                      : [
                          l.targetSuggestion(_amount(l, r, r.suggested)),
                          if (r.grams != null) l.targetGrams(n0(r.grams!)),
                        ].join(' · '),
                  style: _wrong
                      ? context.small.copyWith(color: context.frisk.danger)
                      : context.small,
                ),
              ],
            ),
          ),
          SizedBox(
            width: 84,
            child: Focus(
              skipTraversal: true,
              canRequestFocus: false,
              onFocusChange: (on) {
                if (!on && mounted) _left();
              },
              child: Semantics(
                label: _name(l, r),
                child: TextBox(
                  key: ValueKey('target ${r.key}'),
                  controller: _c,
                  hint: numText(r.suggested),
                  keyboard: const TextInputType.numberWithOptions(
                    decimal: true,
                  ),
                ),
              ),
            ),
          ),
          SizedBox(width: 54, child: Text(_unit(l, r), style: context.small)),
          IconButton(
            icon: const Icon(Ic.undo),
            iconSize: 17,
            tooltip: '${l.targetUseSuggestion}: ${_name(l, r)}',
            onPressed: r.own ? () => _set(null) : null,
          ),
        ],
      ),
    );
  }
}
