import 'package:material_ui/material_ui.dart';

import '../library/pick_grocery.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/num_value.dart';
import '../ui/widgets.dart';

/// Where a dish's numbers come from.
String sourceName(L10n l, String source) => switch (source) {
  'menu' => l.fromMenu,
  'built' => l.fromIngredients,
  _ => l.estimated,
};

/// Edits a dish, or makes one (at the place with the id `place`). Its id when saved.
Future<String?> openDishEditor(
  BuildContext context, {
  String? id,
  String? place,
}) async {
  final DishDraft d;
  final List<String> places;
  try {
    d = await core.dishDraft(id: id, place: place);
    places = [for (final p in (await core.out(q: '')).places) p.name];
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  return Navigator.push<String>(
    context,
    MaterialPageRoute(
      fullscreenDialog: true,
      builder: (_) => _DishEditor(d, places),
    ),
  );
}

class _DishEditor extends StatefulWidget {
  const _DishEditor(this.d, this.places);
  final DishDraft d;
  final List<String> places;

  @override
  State<_DishEditor> createState() => _DishEditorState();
}

class _DishEditorState extends State<_DishEditor> {
  late final _place = TextEditingController(text: widget.d.place);
  late final _name = TextEditingController(text: widget.d.name);
  late final _note = TextEditingController(text: widget.d.note);
  late String _source = widget.d.source;
  late final _kcal = NumValue(widget.d.kcal);
  late final _protein = NumValue(widget.d.protein);
  late final _fat = NumValue(widget.d.fat);
  late final _satfat = NumValue(widget.d.satfat);
  late final _carbs = NumValue(widget.d.carbs);
  late final _sugars = NumValue(widget.d.sugars);
  late final _fiber = NumValue(widget.d.fiber);
  late final _salt = NumValue(widget.d.salt);
  late final _nums = [
    _kcal,
    _protein,
    _fat,
    _satfat,
    _carbs,
    _sugars,
    _fiber,
    _salt,
  ];
  late List<PartDraft> _parts = widget.d.parts;
  late bool _extra = widget.d.restaurantExtra;
  bool _busy = false;

  late final String _before;
  String _state() => [
    for (final c in [_place, _name, _note, ..._nums.map((n) => n.c)]) c.text,
    _source,
    _extra,
    for (final p in _parts) '${p.groceryId}${p.recipeId}${p.amount}${p.unit}',
  ].join('\u0000');

  @override
  void initState() {
    super.initState();
    _before = _state();
  }

  @override
  void dispose() {
    for (final c in [_place, _name, _note, ..._nums.map((n) => n.c)]) {
      c.dispose();
    }
    super.dispose();
  }

  DishDraft get _draft => DishDraft(
    id: widget.d.id,
    place: _place.text,
    name: _name.text,
    source: _source,
    note: _note.text,
    kcal: _kcal.value,
    protein: _protein.value,
    fat: _fat.value,
    satfat: _satfat.value,
    carbs: _carbs.value,
    sugars: _sugars.value,
    fiber: _fiber.value,
    salt: _salt.value,
    restaurantExtra: _extra,
    parts: _parts,
  );

  Future<void> _save() async {
    if (_source != 'built' && _nums.any((n) => !n.ok)) {
      say(ScaffoldMessenger.of(context), context.l10n.errValues);
      return;
    }
    setState(() => _busy = true);
    String? id;
    await change(context, () async => id = await core.saveDish(draft: _draft));
    if (!mounted) return;
    setState(() => _busy = false);
    if (id != null) Navigator.pop(context, id);
  }

  Future<void> _add({required bool recipe}) async {
    final l = context.l10n;
    final id = recipe
        ? await pickRecipe(context, title: l.addRecipe)
        : await pickGrocery(context, title: l.addIngredient);
    if (id == null || !mounted) return;
    final p = await core.partDraft(
      grocery: recipe ? null : id,
      recipe: recipe ? id : null,
    );
    if (!mounted) return;
    final done = await _editPart(context, p, adding: true);
    if (done?.part != null) setState(() => _parts = [..._parts, done!.part!]);
  }

  Future<void> _open(int i) async {
    final done = await _editPart(context, _parts[i]);
    if (done == null) return;
    setState(
      () => _parts = [..._parts.take(i), ?done.part, ..._parts.skip(i + 1)],
    );
  }

  /// Places matching what is typed, to choose instead of writing it all.
  List<String> get _matching {
    final q = _place.text.trim().toLowerCase();
    if (q.isEmpty || widget.places.any((p) => p.toLowerCase() == q)) {
      return const [];
    }
    return [
      for (final p in widget.places)
        if (p.toLowerCase().contains(q)) p,
    ].take(5).toList();
  }

  Widget _values(L10n l) {
    NumberField field(NumValue n, String label) =>
        NumberField(controller: n.c, label: label);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Heading('${l.nutrition} ${l.perServing}'),
        FieldGrid(
          children: [
            field(_kcal, l.kcal),
            field(_protein, '${l.protein} (g)'),
            field(_carbs, '${l.carbs} (g)'),
            field(_fat, '${l.fat} (g)'),
            field(_satfat, '${l.satfat} (g)'),
            field(_sugars, '${l.sugars} (g)'),
            field(_fiber, '${l.fiber} (g)'),
            field(_salt, '${l.salt} (g)'),
          ],
        ),
        const SizedBox(height: 6),
        Text(l.onlyKcalNeeded, style: context.small),
      ],
    );
  }

  Widget _plate(L10n l) => Loader<DishCount>(
    watch: (_parts, _extra),
    load: () => core.countDish(draft: _draft),
    builder: (context, c) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Heading(l.onThePlate),
        if (_parts.isEmpty) Text(l.onThePlateHelp, style: context.small),
        // while it is counted again there may be fewer counts than parts
        for (final (i, p) in _parts.indexed)
          ListTile(
            contentPadding: const EdgeInsets.symmetric(horizontal: 4),
            title: Text(p.name),
            subtitle: i >= c.parts.length
                ? null
                : Text(
                    [
                      c.parts[i].amount,
                      if (!c.parts[i].counted) l.notCounted,
                    ].join(' · '),
                    style: context.small,
                  ),
            trailing: i >= c.parts.length || c.parts[i].kcal == null
                ? null
                : Text(l.kcalValue(n0(c.parts[i].kcal!)), style: context.small),
            onTap: () => _open(i),
          ),
        Wrap(
          spacing: 4,
          children: [
            TextButton.icon(
              onPressed: () => _add(recipe: false),
              icon: const Icon(Icons.add),
              label: Text(l.addIngredient),
            ),
            TextButton.icon(
              onPressed: () => _add(recipe: true),
              icon: const Icon(Icons.menu_book_outlined),
              label: Text(l.addRecipe),
            ),
          ],
        ),
        SwitchListTile(
          contentPadding: const EdgeInsets.symmetric(horizontal: 4),
          title: Text(l.restaurantExtra),
          subtitle: Text(l.restaurantExtraHelp, style: context.small),
          value: _extra,
          onChanged: (on) => setState(() => _extra = on),
        ),
        const SizedBox(height: 8),
        Semantics(
          liveRegion: true,
          child: Text(
            c.kcal == null ? '–' : l.perPortion(n0(c.kcal!)),
            style: context.text.headlineSmall,
          ),
        ),
        Text(
          '${l.protein} ${n0(c.protein)} g · ${l.carbs} ${n0(c.carbs)} g · ${l.fat} ${n0(c.fat)} g',
          style: context.small,
        ),
      ],
    ),
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (done, _) async {
        if (done) return;
        final navigator = Navigator.of(context);
        if (_state() == _before ||
            await confirm(context, l.discard, yes: l.discardYes)) {
          navigator.pop();
        }
      },
      child: Scaffold(
        appBar: AppBar(
          title: Text(widget.d.id == null ? l.newDish : l.editDish),
          actions: [
            Padding(
              padding: const EdgeInsets.only(right: 12),
              child: FilledButton(
                onPressed: _busy ? null : _save,
                child: Text(l.save),
              ),
            ),
          ],
        ),
        body: PageList(
          maxWidth: 560,
          children: [
            TextField(
              controller: _place,
              autofocus: widget.d.place.isEmpty,
              textCapitalization: TextCapitalization.words,
              onChanged: (_) => setState(() {}),
              decoration: InputDecoration(labelText: l.place),
            ),
            if (_matching.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Wrap(
                  spacing: 8,
                  runSpacing: 4,
                  children: [
                    for (final p in _matching)
                      ActionChip(
                        label: Text(p),
                        onPressed: () => setState(() => _place.text = p),
                      ),
                  ],
                ),
              ),
            const SizedBox(height: 12),
            TextField(
              controller: _name,
              autofocus: widget.d.id == null && widget.d.place.isNotEmpty,
              textCapitalization: TextCapitalization.sentences,
              decoration: InputDecoration(labelText: l.dish),
            ),
            Heading(l.numbersFrom),
            Wrap(
              spacing: 8,
              runSpacing: 4,
              children: [
                for (final s in ['guess', 'menu', 'built'])
                  ChoiceChip(
                    label: Text(sourceName(l, s)),
                    selected: s == _source,
                    showCheckmark: false,
                    onSelected: (_) => setState(() => _source = s),
                  ),
              ],
            ),
            if (_source == 'built') _plate(l) else _values(l),
            const SizedBox(height: 20),
            TextField(
              controller: _note,
              maxLines: null,
              textCapitalization: TextCapitalization.sentences,
              decoration: InputDecoration(labelText: l.noteLabel),
            ),
          ],
        ),
      ),
    );
  }
}

/// How much of something is on the plate. `part` null: take it away.
Future<({PartDraft? part})?> _editPart(
  BuildContext context,
  PartDraft p, {
  bool adding = false,
}) => showAppSheet(context, (_) => _PartSheet(p, adding: adding));

class _PartSheet extends StatefulWidget {
  const _PartSheet(this.p, {required this.adding});
  final PartDraft p;
  final bool adding;

  @override
  State<_PartSheet> createState() => _PartSheetState();
}

class _PartSheetState extends State<_PartSheet> {
  late final _amount = TextEditingController(text: numText(widget.p.amount));
  late String? _unit = widget.p.unit;

  @override
  void dispose() {
    _amount.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final p = widget.p;
    final n = core.readNumber(text: _amount.text);
    void close(PartDraft? part) =>
        Navigator.pop<({PartDraft? part})>(context, (part: part));
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(p.name, style: context.text.titleLarge),
          const SizedBox(height: 14),
          NumberField(
            controller: _amount,
            label: p.recipeId != null ? l.portionsLabel : l.amount,
            autofocus: true,
            onChanged: (_) => setState(() {}),
          ),
          if (p.units.isNotEmpty) ...[
            const SizedBox(height: 10),
            Wrap(
              spacing: 8,
              runSpacing: 4,
              children: [
                for (final u in p.units)
                  ChoiceChip(
                    label: Text(u),
                    selected: u == _unit,
                    showCheckmark: false,
                    onSelected: (_) => setState(() => _unit = u),
                  ),
              ],
            ),
          ],
          const SizedBox(height: 16),
          FilledButton(
            onPressed: n == null || n <= 0
                ? null
                : () => close(
                    PartDraft(
                      groceryId: p.groceryId,
                      recipeId: p.recipeId,
                      name: p.name,
                      amount: n,
                      unit: _unit,
                      units: p.units,
                    ),
                  ),
            child: Text(widget.adding ? l.add : l.ready),
          ),
          if (!widget.adding)
            TextButton(onPressed: () => close(null), child: Text(l.remove)),
        ],
      ),
    );
  }
}
