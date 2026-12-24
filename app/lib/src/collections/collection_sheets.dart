import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../sync/peers.dart';
import '../ui/widgets.dart';

/// "måndag" or "mån"; 1 = Monday.
String weekdayName(int d, {bool short = false}) =>
    // 2024 began on a Monday
    DateFormat(short ? 'E' : 'EEEE').format(DateTime(2024, 1, d));

/// A menu's days to pick from, "no day" first.
class DayChips extends StatelessWidget {
  const DayChips(
    this.c, {
    super.key,
    this.selected,
    this.none = true,
    required this.onPicked,
  });

  /// Whose days have dates; none: only their names.
  final CollectionView? c;
  final int? selected;

  /// "No day" shows as picked when no day is.
  final bool none;
  final ValueChanged<int?> onPicked;

  @override
  Widget build(BuildContext context) {
    final dates = {
      for (final d in c?.days ?? const <CollectionDay>[]) d.weekday: d.date,
    };
    return Chips(
      children: [
        Pick(
          context.l10n.noDay,
          on: none && selected == null,
          onTap: () => onPicked(null),
        ),
        for (var d = 1; d <= 7; d++)
          Pick(
            dates[d] == null
                ? weekdayName(d)
                : '${weekdayName(d)} ${shortDay(dates[d]!)}',
            on: d == selected,
            onTap: () => onPicked(d),
          ),
      ],
    );
  }
}

/// Makes a collection, or changes the one given; returns its id.
Future<String?> editCollection(
  BuildContext context, {
  CollectionView? now,
}) async {
  final weeks = await core.weekChoices(today: today(), chosen: now?.week);
  if (!context.mounted) return null;
  return showAppSheet<String>(
    context,
    (_) => _Edit(now, weeks),
    title: now == null ? context.l10n.newCollection : context.l10n.settings,
  );
}

class _Edit extends StatefulWidget {
  const _Edit(this.now, this.weeks);
  final CollectionView? now;
  final List<WeekChoice> weeks;

  @override
  State<_Edit> createState() => _EditState();
}

class _EditState extends State<_Edit> {
  late final _name = TextEditingController(text: widget.now?.name);
  late bool _byDay = widget.now?.byDay ?? false;
  late String? _week = widget.now?.week;

  /// The name written here for the week picked; one typed by hand is left alone.
  String? _given;

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  WeekChoice? _of(String? week) =>
      widget.weeks.where((w) => w.week == week).firstOrNull;

  void _pick(String? week) => setState(() {
    _week = week;
    final w = _of(week);
    final typed = _name.text.trim();
    if (w != null && (typed.isEmpty || typed == _given)) {
      _name.text = _given = context.l10n.weekN('${w.number}');
    }
  });

  void _plan(bool on) {
    setState(() => _byDay = on);
    if (on && widget.now == null && _week == null) {
      _pick(widget.weeks.where((w) => w.suggested).firstOrNull?.week);
    }
  }

  Future<void> _save() async {
    String? id;
    final ok = await change(
      context,
      () async => id = await core.saveCollection(
        id: widget.now?.id,
        name: _name.text,
        byDay: _byDay,
        week: _byDay ? _week : null,
      ),
    );
    if (ok && mounted) Navigator.pop(context, id);
  }

  Future<void> _delete() async {
    final l = context.l10n;
    final c = widget.now!;
    if (!await confirm(
          context,
          l.removeCollection,
          help: [
            l.removeCollectionHelp,
            if (c.shared.isNotEmpty) l.removeShared,
          ].join(' '),
        ) ||
        !mounted) {
      return;
    }
    // leave first: the page must not try to show what is gone
    Navigator.pop(context);
    Frame.instance.navigator.currentState!.pop();
    await core.deleteCollection(id: c.id);
    Changes.instance.bump();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final now = widget.now;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextBox(
          controller: _name,
          label: l.nameField,
          onSubmitted: (_) => _save(),
        ),
        const SizedBox(height: 16),
        CheckRow(
          l.planByDay,
          help: l.planByDayHelp,
          on: _byDay,
          onChanged: _plan,
        ),
        if (_byDay) ...[
          const SizedBox(height: 16),
          Field(
            l.weekOptional,
            child: Select<String?>(
              value: _week,
              options: [
                (null, l.noWeek),
                for (final w in widget.weeks)
                  (
                    w.week,
                    '${l.weekN('${w.number}')} · '
                        '${w.thisWeek ? l.thisWeek.toLowerCase() : '${shortDay(w.from)} – ${shortDay(w.to)}'}',
                  ),
              ],
              onChanged: _pick,
            ),
          ),
        ],
        if (now != null) ...[
          const SizedBox(height: 18),
          ShareWith(now.id, collection: true),
        ],
        SheetActions(
          main: FilledButton(onPressed: _save, child: Text(l.save)),
        ),
        if (now != null) ...[
          const SizedBox(height: 10),
          RemoveButton(onPressed: _delete, label: l.removeCollectionLong),
        ],
      ],
    );
  }
}

/// "Spara i …": taps a recipe into collections and out of them. A menu asks for the
/// day. `servings`: null = as the recipe is written.
Future<void> saveRecipeIn(
  BuildContext context, {
  required String recipe,
  required String title,
  double? servings,
}) => showAppSheet<void>(
  context,
  (_) => _SaveIn(recipe: recipe, servings: servings),
  title: context.l10n.saveIn,
  sub: title,
);

class _SaveIn extends StatefulWidget {
  const _SaveIn({required this.recipe, this.servings});
  final String recipe;
  final double? servings;

  @override
  State<_SaveIn> createState() => _SaveInState();
}

class _SaveInState extends State<_SaveIn> {
  /// The menu whose days are shown.
  String? _dayFor;

  Future<void> _add(String collection, int? weekday) async {
    setState(() => _dayFor = null);
    await change(
      context,
      () => core.addToCollection(
        collection: collection,
        recipe: widget.recipe,
        title: '',
        weekday: weekday,
        servings: widget.servings,
      ),
    );
  }

  Future<void> _tap(CollectionSummary c) async {
    if (c.has > 0) {
      await change(
        context,
        () =>
            core.removeFromCollection(collection: c.id, recipe: widget.recipe),
      );
    } else if (c.byDay) {
      setState(() => _dayFor = _dayFor == c.id ? null : c.id);
    } else {
      await _add(c.id, null);
    }
  }

  Future<void> _new() async {
    final id = await editCollection(context);
    if (id == null || !mounted) return;
    final all = await core.collections(today: today());
    final made = all.where((c) => c.id == id).firstOrNull;
    if (made != null && mounted) await _tap(made);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<List<CollectionSummary>>(
      load: () => core.collections(today: today(), recipe: widget.recipe),
      builder: (context, all) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 6,
        children: [
          if (all.isEmpty) Text(l.noCollectionsYet, style: context.small),
          for (final c in all) ...[
            _SaveRow(c, onTap: () => _tap(c)),
            if (_dayFor == c.id)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 6),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 8,
                  children: [
                    Text(l.pickDayOptional, style: context.small),
                    DayChips(null, none: false, onPicked: (d) => _add(c.id, d)),
                  ],
                ),
              ),
          ],
          const SizedBox(height: 6),
          OutlinedButton.icon(
            onPressed: _new,
            icon: const Icon(Ic.plus),
            label: Text(l.newCollection),
          ),
          Align(
            alignment: Alignment.centerRight,
            child: TextButton(
              style: TextButton.styleFrom(
                padding: EdgeInsets.zero,
                textStyle: context.small.copyWith(fontWeight: FontWeight.w600),
              ),
              onPressed: () {
                Navigator.pop(context);
                Frame.instance.go(Part.recipes, tab: 1);
              },
              child: Text('${l.allCollections} →'),
            ),
          ),
        ],
      ),
    );
  }
}

/// A collection to save in: ticked and green when it is there.
class _SaveRow extends StatelessWidget {
  const _SaveRow(this.c, {required this.onTap});
  final CollectionSummary c;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final on = c.has > 0;
    return Semantics(
      checked: on,
      child: Material(
        color: on ? context.colors.primaryContainer : Colors.transparent,
        shape: RoundedRectangleBorder(
          borderRadius: radius,
          side: BorderSide(
            color: on ? context.colors.primary : context.frisk.line,
            width: 1.5,
          ),
        ),
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: onTap,
          child: Container(
            constraints: const BoxConstraints(minHeight: 52),
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
            child: Row(
              spacing: 12,
              children: [
                Container(
                  width: 24,
                  height: 24,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: on ? context.colors.primary : null,
                    borderRadius: BorderRadius.circular(6),
                    border: Border.all(
                      color: on ? context.colors.primary : context.frisk.muted,
                      width: 2,
                    ),
                  ),
                  child: on
                      ? Icon(
                          Ic.checkBold,
                          size: 14,
                          color: context.colors.onPrimary,
                        )
                      : null,
                ),
                Expanded(
                  child: Wrap(
                    spacing: 12,
                    crossAxisAlignment: WrapCrossAlignment.center,
                    children: [
                      Text(
                        c.name,
                        style: context.text.labelLarge!.copyWith(fontSize: 17),
                      ),
                      if (c.byDay)
                        Row(
                          mainAxisSize: MainAxisSize.min,
                          spacing: 5,
                          children: [
                            Icon(
                              Ic.calendar,
                              size: 14,
                              color: context.frisk.muted,
                            ),
                            Text(
                              c.thisWeek ? l.thisWeek : l.weeklyMenu,
                              style: context.small,
                            ),
                          ],
                        ),
                    ],
                  ),
                ),
                if (c.shared.isNotEmpty)
                  Icon(Ic.people, color: context.frisk.muted),
                if (c.has > 1) Tag('×${c.has}'),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
