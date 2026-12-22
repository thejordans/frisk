import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// "måndag" or "mån"; 1 = Monday.
String weekdayName(int d, {bool short = false}) =>
    // 2024 began on a Monday
    DateFormat(short ? 'E' : 'EEEE', 'sv').format(DateTime(2024, 1, d));

/// A menu's days to pick from, and "no day yet".
class DayChips extends StatelessWidget {
  const DayChips({
    super.key,
    this.selected,
    this.none = false,
    required this.onPicked,
  });

  final int? selected;

  /// "No day" is what is picked now.
  final bool none;
  final ValueChanged<int?> onPicked;

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 8,
    runSpacing: 4,
    children: [
      for (var d = 1; d <= 7; d++)
        ChoiceChip(
          label: Text(weekdayName(d, short: true)),
          tooltip: weekdayName(d),
          selected: d == selected,
          showCheckmark: false,
          onSelected: (_) => onPicked(d),
        ),
      ChoiceChip(
        label: Text(context.l10n.noDay),
        selected: none,
        showCheckmark: false,
        onSelected: (_) => onPicked(null),
      ),
    ],
  );
}

/// Makes a collection, or changes the one given; returns its id.
Future<String?> editCollection(
  BuildContext context, {
  CollectionView? now,
}) async {
  final weeks = await core.weekChoices(today: today(), chosen: now?.week);
  if (!context.mounted) return null;
  return showAppSheet<String>(context, (_) => _Edit(now, weeks));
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

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            widget.now == null ? l.newCollection : l.editCollection,
            style: context.text.titleLarge,
          ),
          const SizedBox(height: 14),
          TextField(
            controller: _name,
            textCapitalization: TextCapitalization.sentences,
            decoration: InputDecoration(labelText: l.collectionName),
            onSubmitted: (_) => _save(),
          ),
          SwitchListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(l.byDay),
            subtitle: Text(l.byDayHelp, style: context.small),
            value: _byDay,
            onChanged: _plan,
          ),
          if (_byDay) ...[
            const SizedBox(height: 6),
            DropdownButtonFormField<String?>(
              key: ValueKey(_week),
              initialValue: _week,
              isExpanded: true,
              decoration: InputDecoration(labelText: l.forWeek),
              items: [
                DropdownMenuItem(child: Text(l.noWeek)),
                for (final w in widget.weeks)
                  DropdownMenuItem(
                    value: w.week,
                    child: Text(
                      '${l.weekN('${w.number}')} · '
                      '${w.thisWeek ? l.thisWeek.toLowerCase() : '${shortDay(w.from)} – ${shortDay(w.to)}'}',
                    ),
                  ),
              ],
              onChanged: _pick,
            ),
          ],
          const SizedBox(height: 16),
          FilledButton(onPressed: _save, child: Text(l.save)),
        ],
      ),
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
  (_) => _SaveIn(recipe: recipe, title: title, servings: servings),
);

class _SaveIn extends StatefulWidget {
  const _SaveIn({required this.recipe, required this.title, this.servings});
  final String recipe, title;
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
      builder: (context, all) => SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(l.saveIn, style: context.text.titleLarge),
            Text(widget.title, style: context.small),
            const SizedBox(height: 8),
            for (final c in all)
              // weeks that have been are only in the way, unless it is in them
              if (c.group != 'past' || c.has > 0) ...[
                CheckboxListTile(
                  contentPadding: EdgeInsets.zero,
                  controlAffinity: ListTileControlAffinity.leading,
                  value: c.has > 0,
                  onChanged: (_) => _tap(c),
                  title: Text(c.name),
                  subtitle: c.byDay
                      ? Text(
                          c.thisWeek ? l.thisWeek : l.weeklyMenu,
                          style: context.small,
                        )
                      : null,
                ),
                if (_dayFor == c.id)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: DayChips(onPicked: (d) => _add(c.id, d)),
                  ),
              ],
            ListTile(
              contentPadding: const EdgeInsets.symmetric(horizontal: 12),
              leading: const Icon(Icons.add),
              title: Text(l.newCollection),
              onTap: _new,
            ),
          ],
        ),
      ),
    );
  }
}
