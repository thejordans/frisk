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

/// On the profile: what the chosen way of tracking counts against.
class TargetsTile extends StatelessWidget {
  const TargetsTile({super.key, required this.tracking});
  final String tracking;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    if (tracking == 'kcal') return const SizedBox.shrink();
    return Loader<TargetChoices>(
      loading: const SizedBox(height: 64),
      load: () => core.targetChoices(day: today()),
      builder: (context, t) {
        if (tracking == 'points') return _Row(t.points);
        final own = t.groups.expand((g) => g.rows).where((r) => r.own).length;
        return ListTile(
          contentPadding: EdgeInsets.zero,
          title: Text(l.targetsTitle),
          subtitle: Text(
            own == 0 ? l.targetsSuggested : l.targetsOwn(own),
            style: context.small,
          ),
          trailing: const Icon(Icons.chevron_right),
          onTap: () => Navigator.push<void>(
            context,
            MaterialPageRoute(builder: (_) => const _TargetsPage()),
          ),
        );
      },
    );
  }
}

class _TargetsPage extends StatelessWidget {
  const _TargetsPage();

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(title: Text(l.targetsTitle)),
      body: Loader<TargetChoices>(
        load: () => core.targetChoices(day: today()),
        builder: (context, t) => PageList(
          maxWidth: 560,
          children: [
            Text(l.targetsHelp, style: context.small),
            for (final g in t.groups) ...[
              Heading(switch (g.key) {
                'more' => l.balMore,
                'less' => l.balLess,
                _ => l.targetsNutrients,
              }),
              if (g.key != 'more')
                Text(
                  g.key == 'less' ? l.targetsLessHelp : l.targetsNutrientsHelp,
                  style: context.small,
                ),
              for (final r in g.rows) _Row(r),
            ],
            if (t.groups.any((g) => g.rows.any((r) => r.own))) ...[
              const SizedBox(height: 16),
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton(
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
                  child: Text(l.targetsReset),
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _Row extends StatelessWidget {
  const _Row(this.r);
  final TargetRow r;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final more = [
      if (r.own) l.targetSuggestion(_amount(l, r, r.suggested)),
      if (r.grams != null) l.targetGrams(n0(r.grams!)),
    ].join(' · ');
    return ListTile(
      contentPadding: EdgeInsets.zero,
      title: Text(_name(l, r)),
      subtitle: more.isEmpty ? null : Text(more, style: context.small),
      trailing: Text(
        _amount(l, r, r.value),
        style: r.own
            ? context.text.labelLarge!.copyWith(color: context.colors.primary)
            : context.small,
      ),
      onTap: () => showAppSheet<void>(context, (_) => _TargetSheet(r)),
    );
  }
}

class _TargetSheet extends StatefulWidget {
  const _TargetSheet(this.r);
  final TargetRow r;

  @override
  State<_TargetSheet> createState() => _TargetSheetState();
}

class _TargetSheetState extends State<_TargetSheet> {
  late final _c = TextEditingController(text: numText(widget.r.value));

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  Future<void> _set(double? v) async {
    if (await change(
          context,
          () => core.setTarget(key: widget.r.key, value: v, day: today()),
        ) &&
        mounted) {
      Navigator.pop(context);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final r = widget.r;
    final v = core.readNumber(text: _c.text);
    final ok = v != null && v >= r.min && v <= r.max;
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(_name(l, r), style: context.text.titleLarge),
          const SizedBox(height: 14),
          NumberField(
            controller: _c,
            label: l.goal,
            autofocus: true,
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 6),
          Text(
            ok || _c.text.trim().isEmpty
                ? [
                    if (v != null) _amount(l, r, v),
                    l.targetSuggestion(_amount(l, r, r.suggested)),
                  ].join(' · ')
                : l.targetRange(_number.format(r.min), _number.format(r.max)),
            style: context.small,
          ),
          const SizedBox(height: 16),
          FilledButton(
            onPressed: ok ? () => _set(v) : null,
            child: Text(l.save),
          ),
          if (r.own)
            TextButton(
              onPressed: () => _set(null),
              child: Text(l.targetUseSuggestion),
            ),
        ],
      ),
    );
  }
}
