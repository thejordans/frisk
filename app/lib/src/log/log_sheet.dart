import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../out/out_page.dart';
import '../products/products.dart';
import '../tips/tips.dart';
import '../ui/widgets.dart';
import 'line_sheet.dart';

const _meals = ['breakfast', 'lunch', 'dinner', 'snack'];

/// "1½ dl", or "2 portioner" for what is counted in portions.
String entryAmount(L10n l, EntryView e) => e.kind == 'grocery'
    ? e.amountText
    : e.amount == 1
    ? l.onePortion
    : l.portions(e.amountText);

/// Finding something to log for a meal.
Future<void> openLogSearch(BuildContext context, String day, String meal) =>
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (_) => LogSearchPage(day: day, meal: meal),
      ),
    );

/// The amount sheet for something found (or a recipe from its page).
/// `picks`: alternatives and kinds picked there. Returns the meal it was logged to.
Future<String?> openAmount(
  BuildContext context, {
  required String day,
  required String meal,
  required String kind,
  required String id,
  double? amount,
  String? unit,
  String? picks,
}) async {
  final LogOptions o;
  try {
    o = await core.logOptions(kind: kind, id: id);
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  return showAppSheet<String>(
    context,
    (_) => _AmountSheet(
      day: day,
      meal: meal,
      kind: kind,
      id: id,
      title: o.title,
      amount: amount ?? o.amount,
      unit: amount == null ? o.unit : unit,
      units: o.units,
      hasValues: o.hasValues,
      hasLines: o.hasLines,
      picks: picks,
    ),
  );
}

/// Changing something logged.
Future<void> openEntry(BuildContext context, String day, EntryView e) async {
  if (e.kind == 'quick' || e.of == null) {
    await showAppSheet<String>(
      context,
      (_) => _QuickSheet(day: day, meal: e.meal, entry: e),
    );
    return;
  }
  var units = const <String>[];
  var hasLines = false;
  // what it is may be gone since: then only its amount can change
  try {
    final o = await core.logOptions(kind: e.kind, id: e.of!);
    units = o.units;
    hasLines = o.hasLines;
  } catch (_) {}
  if (!context.mounted) return;
  await showAppSheet<String>(
    context,
    (_) => _AmountSheet(
      day: day,
      meal: e.meal,
      kind: e.kind,
      id: e.of!,
      title: e.title,
      amount: e.amount ?? 1,
      unit: e.unit,
      units: units,
      hasValues: true,
      hasLines: hasLines,
      picks: e.picks,
      entry: e,
    ),
  );
}

class LogSearchPage extends StatefulWidget {
  const LogSearchPage({super.key, required this.day, required this.meal});
  final String day, meal;

  @override
  State<LogSearchPage> createState() => _LogSearchPageState();
}

class _LogSearchPageState extends State<LogSearchPage> {
  final _q = TextEditingController();

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  Future<void> _done(Future<String?> sheet) async {
    final meal = await sheet;
    if (meal == null || !mounted) return;
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    Navigator.pop(context);
    say(messenger, l.logged(mealName(l, meal).toLowerCase()));
  }

  /// A product scanned or found in the shops goes straight to its amount.
  Future<void> _product(Future<String?> found) async {
    final id = await found;
    if (id == null || !mounted) return;
    await _done(
      openAmount(
        context,
        day: widget.day,
        meal: widget.meal,
        kind: 'grocery',
        id: id,
      ),
    );
  }

  void _suggested(String kind, String id) => _done(
    openAmount(context, day: widget.day, meal: widget.meal, kind: kind, id: id),
  );

  void _pick(LogHit h) => _done(
    h.kind == 'quick' || h.id == null
        ? showAppSheet<String>(
            context,
            (_) => _QuickSheet(day: widget.day, meal: widget.meal, like: h),
          )
        : openAmount(
            context,
            day: widget.day,
            meal: widget.meal,
            kind: h.kind,
            id: h.id!,
            amount: h.amount,
            unit: h.unit,
          ),
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final q = _q.text;
    return Scaffold(
      appBar: AppBar(
        title: Text(l.addTo(mealName(l, widget.meal).toLowerCase())),
        actions: [
          IconButton(
            icon: const Icon(Icons.barcode_reader),
            tooltip: l.scan,
            onPressed: () => _product(scanProduct(context)),
          ),
        ],
      ),
      body: Loader<List<LogHit>>(
        watch: q,
        load: () => core.searchLog(q: q),
        builder: (context, hits) => PageList(
          maxWidth: 560,
          children: [
            SearchField(
              controller: _q,
              hint: l.logSearch,
              autofocus: true,
              onChanged: (_) => setState(() {}),
            ),
            const SizedBox(height: 8),
            _Row(
              icon: Icons.bolt,
              title: l.quickEntry,
              onTap: () => _done(
                showAppSheet<String>(
                  context,
                  (_) => _QuickSheet(
                    day: widget.day,
                    meal: widget.meal,
                    title: q.trim(),
                  ),
                ),
              ),
            ),
            _Row(
              icon: Icons.storefront_outlined,
              title: l.eatingOut,
              onTap: () => _done(
                openOut(context, log: (day: widget.day, meal: widget.meal)),
              ),
            ),
            if (q.trim().isEmpty)
              LogSuggestions(
                day: widget.day,
                onRecipe: (id) => _suggested('recipe', id),
                onFood: (id) => _suggested('grocery', id),
              ),
            if (hits.isEmpty)
              Padding(
                padding: const EdgeInsets.all(20),
                child: Text(
                  q.trim().isEmpty ? l.nothingLogged : l.nothingFound(q.trim()),
                  style: context.small,
                  textAlign: TextAlign.center,
                ),
              )
            else if (q.trim().isEmpty)
              Heading(l.recent),
            for (final h in hits)
              _Row(
                icon: switch (h.kind) {
                  'recipe' => Icons.menu_book_outlined,
                  'grocery' => Icons.eco_outlined,
                  'dish' => Icons.storefront_outlined,
                  _ => Icons.bolt,
                },
                title: h.title,
                detail: h.detail,
                value: h.kcal == null
                    ? ''
                    : switch (h.per) {
                        'portion' => l.perPortion(n0(h.kcal!)),
                        '100g' => l.per100(n0(h.kcal!)),
                        _ => l.kcalValue(n0(h.kcal!)),
                      },
                onTap: () => _pick(h),
              ),
            if (q.trim().isNotEmpty)
              ShopSearchTile(
                q: q.trim(),
                onTap: () => _product(searchProducts(context, q.trim())),
              ),
          ],
        ),
      ),
    );
  }
}

class _Row extends StatelessWidget {
  const _Row({
    required this.icon,
    required this.title,
    required this.onTap,
    this.detail = '',
    this.value = '',
  });
  final IconData icon;
  final String title, detail, value;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => ListTile(
    contentPadding: const EdgeInsets.symmetric(horizontal: 4),
    leading: Icon(icon, color: context.colors.primary),
    title: Text(title),
    subtitle: detail.isEmpty ? null : Text(detail, style: context.small),
    trailing: value.isEmpty ? null : Text(value, style: context.small),
    onTap: onTap,
  );
}

class _MealPicker extends StatelessWidget {
  const _MealPicker({required this.meal, required this.onChanged});
  final String meal;
  final ValueChanged<String> onChanged;

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 8,
    runSpacing: 4,
    children: [
      for (final m in _meals)
        ChoiceChip(
          label: Text(mealName(context.l10n, m)),
          selected: m == meal,
          showCheckmark: false,
          onSelected: (_) => onChanged(m),
        ),
    ],
  );
}

Future<void> _remove(BuildContext context, String id) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  final navigator = Navigator.of(context);
  if (!await change(context, () => core.deleteEntry(id: id))) return;
  navigator.pop();
  say(
    messenger,
    l.entryRemoved,
    action: SnackBarAction(
      label: l.undo,
      onPressed: () async {
        await core.restoreEntry(id: id);
        Changes.instance.bump();
      },
    ),
  );
}

class _AmountSheet extends StatefulWidget {
  const _AmountSheet({
    required this.day,
    required this.meal,
    required this.kind,
    required this.id,
    required this.title,
    required this.amount,
    required this.unit,
    required this.units,
    required this.hasValues,
    required this.hasLines,
    this.picks,
    this.entry,
  });

  final String day, meal, kind, id, title;
  final double amount;
  final String? unit;
  final List<String> units;
  final bool hasValues, hasLines;
  final String? picks;

  /// Set when changing something already logged.
  final EntryView? entry;

  @override
  State<_AmountSheet> createState() => _AmountSheetState();
}

class _AmountSheetState extends State<_AmountSheet> {
  late final _amount = TextEditingController(text: numText(widget.amount));
  late String? _unit = widget.unit;
  late String _meal = widget.meal;
  late String? _picks = widget.picks;
  EntryPreview? _preview;
  int _turn = 0;

  @override
  void initState() {
    super.initState();
    _count();
  }

  @override
  void dispose() {
    _amount.dispose();
    super.dispose();
  }

  double? get _n {
    final n = core.readNumber(text: _amount.text);
    return n != null && n > 0 ? n : null;
  }

  NewEntry _entry(double amount) => NewEntry(
    kind: widget.kind,
    id: widget.id,
    amount: amount,
    unit: _unit,
    title: '',
    picks: _picks,
  );

  /// What it gives now. Something already logged keeps its own (frozen) values:
  /// for the same unit they are scaled when saved, so the preview scales them too.
  Future<void> _count() async {
    final n = _n;
    final turn = ++_turn;
    final e = widget.entry;
    EntryPreview? p;
    if (n != null && widget.hasValues) {
      if (e != null &&
          e.unit == _unit &&
          e.picks == _picks &&
          (e.amount ?? 0) > 0) {
        final f = n / e.amount!;
        p = EntryPreview(
          kcal: e.kcal == null ? null : e.kcal! * f,
          protein: (e.protein ?? 0) * f,
          carbs: (e.carbs ?? 0) * f,
          fat: (e.fat ?? 0) * f,
          complete: e.complete,
        );
      } else {
        try {
          p = await core.previewEntry(entry: _entry(n));
        } catch (_) {}
      }
    }
    if (mounted && turn == _turn) setState(() => _preview = p);
  }

  Future<void> _save() async {
    final n = _n;
    if (n == null) return;
    final e = widget.entry;
    final ok = await change(
      context,
      () => e == null
          ? core.addEntry(day: widget.day, meal: _meal, entry: _entry(n))
          : core.updateEntry(id: e.id, meal: _meal, entry: _entry(n)),
    );
    if (ok && mounted) Navigator.pop(context, _meal);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final p = _preview;
    final units = {...widget.units, ?_unit};
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(widget.title, style: context.text.titleLarge),
          const SizedBox(height: 14),
          if (!widget.hasValues)
            Text(l.errNoValues)
          else ...[
            NumberField(
              controller: _amount,
              label: _unit == null ? l.portionsLabel : l.amount,
              autofocus: true,
              onChanged: (_) => _count(),
            ),
            if (_unit != null) ...[
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 4,
                children: [
                  for (final u in units)
                    ChoiceChip(
                      label: Text(core.unitName(unit: u)),
                      selected: u == _unit,
                      showCheckmark: false,
                      onSelected: (_) {
                        setState(() => _unit = u);
                        _count();
                      },
                    ),
                ],
              ),
            ],
            const SizedBox(height: 14),
            Semantics(
              liveRegion: true,
              child: Text(
                p == null
                    ? ' '
                    : '${p.kcal == null ? '–' : l.kcalValue(n0(p.kcal!))}${p.complete ? '' : ' *'}',
                style: context.text.headlineMedium,
              ),
            ),
            Text(
              p == null
                  ? ' '
                  : '${l.protein} ${n0(p.protein)} g · ${l.carbs} ${n0(p.carbs)} g · ${l.fat} ${n0(p.fat)} g',
              style: context.small,
            ),
            if (widget.hasLines)
              Fold(
                title: l.changeIngredients,
                child: EntryLinesList(
                  made: (kind: widget.kind, id: widget.id),
                  eaten: _n ?? widget.amount,
                  picks: _picks,
                  onPicks: (p) {
                    setState(() => _picks = p);
                    _count();
                  },
                ),
              )
            else
              const SizedBox(height: 14),
            _MealPicker(
              meal: _meal,
              onChanged: (m) => setState(() => _meal = m),
            ),
            const SizedBox(height: 16),
            FilledButton(
              onPressed: _n == null ? null : _save,
              child: Text(widget.entry == null ? l.log : l.save),
            ),
          ],
          if (widget.entry != null)
            TextButton(
              onPressed: () => _remove(context, widget.entry!.id),
              child: Text(l.remove),
            ),
        ],
      ),
    );
  }
}

class _QuickSheet extends StatefulWidget {
  const _QuickSheet({
    required this.day,
    required this.meal,
    this.entry,
    this.like,
    this.title = '',
  });

  final String day, meal, title;
  final EntryView? entry;

  /// Something logged before, to log again.
  final LogHit? like;

  @override
  State<_QuickSheet> createState() => _QuickSheetState();
}

class _QuickSheetState extends State<_QuickSheet> {
  late final _title = TextEditingController(
    text: widget.entry?.title ?? widget.like?.title ?? widget.title,
  );
  late final _kcal = _field(widget.entry?.kcal ?? widget.like?.kcal);
  late final _protein = _field(widget.entry?.protein ?? widget.like?.protein);
  late final _carbs = _field(widget.entry?.carbs ?? widget.like?.carbs);
  late final _fat = _field(widget.entry?.fat ?? widget.like?.fat);
  late String _meal = widget.meal;
  String? _tag;

  static TextEditingController _field(double? v) =>
      TextEditingController(text: numText(v));

  @override
  void dispose() {
    for (final c in [_title, _kcal, _protein, _carbs, _fat]) {
      c.dispose();
    }
    super.dispose();
  }

  double? _read(TextEditingController c) => core.readNumber(text: c.text);

  Future<void> _save() async {
    final e = NewEntry(
      kind: 'quick',
      amount: 0,
      title: _title.text,
      kcal: _read(_kcal),
      protein: _read(_protein),
      carbs: _read(_carbs),
      fat: _read(_fat),
      tag: _tag,
    );
    final old = widget.entry;
    final ok = await change(
      context,
      () => old == null
          ? core.addEntry(day: widget.day, meal: _meal, entry: e)
          : core.updateEntry(id: old.id, meal: _meal, entry: e),
    );
    if (ok && mounted) Navigator.pop(context, _meal);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          TextField(
            controller: _title,
            autofocus: _title.text.isEmpty,
            textCapitalization: TextCapitalization.sentences,
            decoration: InputDecoration(labelText: l.name),
          ),
          const SizedBox(height: 10),
          FieldGrid(
            children: [
              NumberField(controller: _kcal, label: l.kcal),
              NumberField(controller: _protein, label: '${l.protein} (g)'),
              NumberField(controller: _carbs, label: '${l.carbs} (g)'),
              NumberField(controller: _fat, label: '${l.fat} (g)'),
            ],
          ),
          if (widget.entry == null) ...[
            const SizedBox(height: 12),
            Wrap(
              spacing: 8,
              children: [
                for (final (key, name) in [
                  ('home', l.tagHome),
                  ('out', l.tagOut),
                  ('sweet', l.tagSweet),
                ])
                  ChoiceChip(
                    label: Text(name),
                    selected: _tag == key,
                    showCheckmark: false,
                    onSelected: (on) => setState(() => _tag = on ? key : null),
                  ),
              ],
            ),
          ],
          const SizedBox(height: 14),
          Text(l.meal, style: context.small),
          const SizedBox(height: 4),
          _MealPicker(meal: _meal, onChanged: (m) => setState(() => _meal = m)),
          const SizedBox(height: 16),
          ListenableBuilder(
            listenable: Listenable.merge([_title, _kcal]),
            builder: (context, _) => FilledButton(
              onPressed: _title.text.trim().isEmpty || _read(_kcal) == null
                  ? null
                  : _save,
              child: Text(widget.entry == null ? l.log : l.save),
            ),
          ),
          if (widget.entry != null)
            TextButton(
              onPressed: () => _remove(context, widget.entry!.id),
              child: Text(l.remove),
            ),
        ],
      ),
    );
  }
}
