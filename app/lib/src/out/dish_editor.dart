import 'package:material_ui/material_ui.dart';

import '../library/part_sheet.dart';
import '../library/pick_grocery.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/hints.dart';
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
  return showAppSheet<String>(
    context,
    (_) => _DishEditor(d, places),
    title: id == null ? context.l10n.newDish : context.l10n.editDish,
    form: true,
    width: 560,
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
    final done = await editPart(context, p, adding: true);
    if (done?.part != null) setState(() => _parts = [..._parts, done!.part!]);
  }

  Future<void> _open(int i) async {
    final done = await editPart(context, _parts[i]);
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
    NumberField field(NumValue n, String label, [Color? dot]) =>
        NumberField(controller: n.c, label: label, dot: dot);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        const SizedBox(height: 18),
        Text(l.perServing, style: context.small),
        const SizedBox(height: 8),
        FieldGrid(
          children: [
            field(_kcal, l.kcal),
            field(_protein, '${l.protein} (g)', context.frisk.protein),
            field(_fat, '${l.fat} (g)', context.frisk.fat),
            field(_carbs, '${l.carbs} (g)', context.frisk.carbs),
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
        const SizedBox(height: 18),
        Text(
          _parts.isEmpty ? l.onThePlateHelp : l.onThePlate,
          style: context.small,
        ),
        // while it is counted again there may be fewer counts than parts
        for (final (i, p) in _parts.indexed)
          PartTile(
            p,
            i < c.parts.length ? c.parts[i] : null,
            onTap: () => _open(i),
          ),
        Hit(
          icon: Ic.plus,
          accent: true,
          title: l.addIngredient,
          onTap: () => _add(recipe: false),
        ),
        Hit(
          icon: Ic.plus,
          accent: true,
          title: l.addRecipe,
          onTap: () => _add(recipe: true),
        ),
        const SizedBox(height: 14),
        CheckRow(
          l.restaurantExtra,
          help: l.restaurantExtraHelp,
          on: _extra,
          onChanged: (on) => setState(() => _extra = on),
        ),
        const SizedBox(height: 14),
        Semantics(
          liveRegion: true,
          child: Text(
            c.kcal == null ? '–' : l.perPortion(n0(c.kcal!)),
            style: context.text.titleSmall!.copyWith(fontSize: 19),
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
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          HintBox(
            hints: [
              for (final p in _matching)
                Hint(p, () => setState(() => _place.text = p)),
            ],
            child: TextBox(
              controller: _place,
              label: l.place,
              autofocus: widget.d.place.isEmpty,
              capitals: TextCapitalization.words,
              onChanged: (_) => setState(() {}),
            ),
          ),
          const SizedBox(height: 16),
          TextBox(
            controller: _name,
            label: l.dish,
            autofocus: widget.d.id == null && widget.d.place.isNotEmpty,
          ),
          const SizedBox(height: 18),
          Text(l.numbersFrom, style: context.small),
          const SizedBox(height: 8),
          Align(
            alignment: Alignment.centerLeft,
            child: Segmented<String>(
              value: _source,
              options: [
                for (final s in ['guess', 'menu', 'built'])
                  (s, sourceName(l, s)),
              ],
              onChanged: (s) => setState(() => _source = s),
            ),
          ),
          if (_source == 'built') _plate(l) else _values(l),
          const SizedBox(height: 18),
          TextBox(controller: _note, label: l.noteLabel, maxLines: null),
          SheetActions(
            main: FilledButton(
              onPressed: _busy ? null : _save,
              child: Text(l.save),
            ),
          ),
        ],
      ),
    );
  }
}
