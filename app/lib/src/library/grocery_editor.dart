import 'package:material_ui/material_ui.dart';

import '../lists/item_sheet.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/num_value.dart';
import '../ui/widgets.dart';
import 'pick_grocery.dart';
import 'values_page.dart';

/// What of an ingredient a form is about.
enum GroceryPart { details, nutrition, weights }

/// Edits an ingredient (null: a new one): one part of it, or all; or fills in a new
/// product from `draft`. Returns its id when saved.
Future<String?> openGroceryEditor(
  BuildContext context,
  String? id, {
  GroceryDraft? draft,
  GroceryPart? part,
}) async {
  final l = context.l10n;
  final GroceryDraft d;
  try {
    d = draft ?? await core.groceryDraft(id: id);
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(l, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  return showAppSheet<String>(
    context,
    (_) => _GroceryEditor(d, core.allCategories(), part),
    title: d.barcode != null
        ? l.prodNew
        : d.id == null
        ? l.newGrocery
        : switch (part) {
            GroceryPart.details => l.detailsMenu,
            GroceryPart.nutrition => l.valuesPer100,
            GroceryPart.weights => l.weightsMenu,
            null => l.editGrocery,
          },
    sub: d.id == null ? null : d.name,
    form: true,
    width: 560,
  );
}

class _GroceryEditor extends StatefulWidget {
  const _GroceryEditor(this.d, this.categories, this.part);
  final GroceryDraft d;
  final List<CategoryView> categories;
  final GroceryPart? part;

  @override
  State<_GroceryEditor> createState() => _GroceryEditorState();
}

class _GroceryEditorState extends State<_GroceryEditor> {
  late final _name = TextEditingController(text: widget.d.name);
  late final _plural = TextEditingController(text: widget.d.plural);
  late final _brand = TextEditingController(text: widget.d.brand);
  late String _category = widget.d.category;
  late final _kcal = NumValue(widget.d.kcal);
  late final _fat = NumValue(widget.d.fat);
  late final _satfat = NumValue(widget.d.satfat);
  late final _carbs = NumValue(widget.d.carbs);
  late final _sugars = NumValue(widget.d.sugars);
  late final _fiber = NumValue(widget.d.fiber);
  late final _protein = NumValue(widget.d.protein);
  late final _salt = NumValue(widget.d.salt);
  late final _dl = NumValue(widget.d.gramsPerDl);
  late final _piece = NumValue(widget.d.gramsPerPiece);
  late final _pack = NumValue(widget.d.gramsPerPack);
  late final _vol = NumValue(widget.d.alcoholVol);
  late LinkView? _parent = widget.d.parent;
  late bool _isKind = widget.d.isKind;
  late String? _color = widget.d.color;
  late String _section = widget.d.shopSection.isEmpty
      ? _of(_category).section
      : widget.d.shopSection;
  late final _others = [
    for (final w in widget.d.otherWeights) (w.unit, NumValue(w.grams)),
  ];

  CategoryView _of(String key) =>
      widget.categories.firstWhere((c) => c.key == key);
  late final _nums = [
    _kcal,
    _fat,
    _satfat,
    _carbs,
    _sugars,
    _fiber,
    _protein,
    _salt,
    _dl,
    _piece,
    _pack,
    _vol,
  ];

  Future<void> _pickParent() async {
    final id = await pickGrocery(
      context,
      title: context.l10n.pickParent,
      without: widget.d.id,
    );
    if (id == null || !mounted) return;
    final g = await core.grocery(id: id);
    if (!mounted) return;
    setState(() => _parent = LinkView(id: g.id, title: g.name));
  }

  /// The form again, with a food's values.
  Future<void> _lmv() async {
    final nr = await pickLmvFood(context, q: _name.text.trim());
    if (nr == null || !mounted) return;
    final navigator = Navigator.of(context);
    final d = await core.fillFromLmv(draft: _draft, nr: nr);
    if (!mounted) return;
    final id = await openGroceryEditor(context, null, draft: d);
    if (id != null && mounted) navigator.pop(id);
  }

  void _addWeight() {
    final left = core
        .otherWeightUnits()
        .where((u) => !_others.any((o) => o.$1 == u))
        .toList();
    showAppSheet<void>(
      context,
      (sheet) => Chips(
        children: [
          for (final u in left)
            ActionChip(
              label: Text(core.unitName(unit: u)),
              onPressed: () {
                Navigator.pop(sheet);
                setState(() => _others.add((u, NumValue(null))));
              },
            ),
        ],
      ),
      title: context.l10n.otherWeight,
    );
  }

  @override
  void dispose() {
    _plural.dispose();
    for (final (_, n) in _others) {
      n.c.dispose();
    }
    _name.dispose();
    _brand.dispose();
    for (final n in _nums) {
      n.c.dispose();
    }
    super.dispose();
  }

  GroceryDraft get _draft => GroceryDraft(
    id: widget.d.id,
    name: _name.text,
    plural: _plural.text,
    brand: _brand.text,
    category: _category,
    parent: _parent,
    isKind: _isKind,
    color: _color,
    shopSection: _section,
    kcal: _kcal.value,
    fat: _fat.value,
    satfat: _satfat.value,
    carbs: _carbs.value,
    sugars: _sugars.value,
    fiber: _fiber.value,
    protein: _protein.value,
    salt: _salt.value,
    gramsPerDl: _dl.value,
    gramsPerPiece: _piece.value,
    gramsPerPack: _pack.value,
    alcoholVol: _vol.value,
    otherWeights: [
      for (final (unit, n) in _others) UnitWeight(unit: unit, grams: n.value),
    ],
    barcode: widget.d.barcode,
    printedSize: widget.d.printedSize,
    knownValues: widget.d.knownValues,
    lmvId: widget.d.lmvId,
  );

  Future<void> _save() async {
    if (_nums.any((n) => !n.ok) || _others.any((o) => !o.$2.ok)) {
      say(ScaffoldMessenger.of(context), context.l10n.errValues);
      return;
    }
    String? id;
    await change(context, () async {
      id = await core.saveGrocery(draft: _draft);
    });
    if (id != null && mounted) Navigator.pop(context, id);
  }

  /// The values from somewhere else in place of these, seen before they are taken.
  void _fetch(Future<void> Function(BuildContext at) get) {
    Navigator.pop(context);
    get(Frame.instance.navigator.currentContext!);
  }

  Widget _num(NumValue n, String label, {Color? dot}) =>
      NumberField(controller: n.c, label: label, dot: dot);

  List<Widget> _details(L10n l) => [
    TextBox(
      controller: _name,
      label: l.name,
      autofocus: widget.d.id == null && widget.d.name.isEmpty,
    ),
    const SizedBox(height: 16),
    TextBox(controller: _plural, label: l.plural, hint: l.pluralHint),
    if (_brand.text.isNotEmpty ||
        widget.d.barcode != null ||
        widget.d.id != null) ...[
      const SizedBox(height: 16),
      TextBox(
        controller: _brand,
        label: l.brand,
        capitals: TextCapitalization.words,
      ),
    ],
    const SizedBox(height: 16),
    Field(
      l.category,
      child: Select<String>(
        value: _category,
        options: [for (final c in widget.categories) (c.key, c.name)],
        onChanged: (v) => setState(() {
          // a section chosen by hand stays
          if (_section == _of(_category).section) {
            _section = _of(v).section;
          }
          _category = v;
        }),
      ),
    ),
    if (_of(_category).color) ...[
      const SizedBox(height: 16),
      ColorPick(value: _color, onChanged: (c) => setState(() => _color = c)),
    ],
    const SizedBox(height: 16),
    Field(
      l.pickParent,
      hint: l.parentHelp,
      child: Picked(
        icon: _parent == null ? Ic.minus : Ic.leaf,
        title: _parent?.title ?? l.noParent,
        detail: '',
        onChange: _pickParent,
      ),
    ),
    if (_parent != null) ...[
      const SizedBox(height: 10),
      CheckRow(
        l.prodKindOf(_parent!.title.toLowerCase()),
        help: l.prodKindOfHelp(_parent!.title.toLowerCase()),
        on: _isKind,
        onChanged: (on) => setState(() => _isKind = on),
      ),
      Align(
        alignment: Alignment.centerLeft,
        child: TextButton(
          style: TextButton.styleFrom(padding: EdgeInsets.zero),
          onPressed: () => setState(() => _parent = null),
          child: Text(l.noParent),
        ),
      ),
    ],
    const SizedBox(height: 6),
    Fold(
      size: FoldSize.small,
      title: l.shopSection,
      child: Field(
        l.shopSection,
        hint: l.shopSectionHelp,
        child: Select<String>(
          value: _section,
          options: [for (final s in core.shopSections()) (s.id, s.title)],
          onChanged: (v) => setState(() => _section = v),
        ),
      ),
    ),
  ];

  List<Widget> _values(L10n l) => [
    FieldGrid(
      children: [
        _num(_kcal, l.kcal),
        _num(_protein, '${l.protein} (g)', dot: context.frisk.protein),
        _num(_fat, '${l.fat} (g)', dot: context.frisk.fat),
        _num(_satfat, '${l.satfat} (g)'),
        _num(_carbs, '${l.carbs} (g)', dot: context.frisk.carbs),
        _num(_sugars, '${l.sugars} (g)'),
        _num(_fiber, '${l.fiber} (g)'),
        _num(_salt, '${l.salt} (g)'),
        if (_category == 'drink' || (widget.d.alcoholVol ?? 0) > 0)
          _num(_vol, l.alcoholVol),
      ],
    ),
  ];

  /// Where values can be had, instead of typing them.
  Widget _sources(L10n l) {
    final d = widget.d;
    final id = d.id;
    final small = OutlinedButton.styleFrom(
      minimumSize: const Size(0, 40),
      padding: const EdgeInsets.symmetric(horizontal: 14),
    );
    return Padding(
      padding: const EdgeInsets.only(bottom: 18),
      child: Chips(
        children: [
          OutlinedButton.icon(
            style: small,
            onPressed: id == null
                ? _lmv
                : () => _fetch((at) => valuesFromLmv(at, id, d.name)),
            icon: const Icon(Ic.search),
            label: Text(l.valuesLmv),
          ),
          if (id != null) ...[
            OutlinedButton(
              style: small,
              onPressed: () => _fetch((at) async {
                if (await confirm(
                      at,
                      l.countZero,
                      help: l.countZeroHelp,
                      yes: l.countZeroYes,
                    ) &&
                    at.mounted) {
                  await change(at, () => core.countAsZero(id: id));
                }
              }),
              child: Text(l.countZeroMenu),
            ),
            if (_nums.any((n) => n.was != null))
              OutlinedButton(
                style: small,
                onPressed: () => _fetch((at) async {
                  if (await confirm(
                        at,
                        l.clearValues,
                        help: l.clearValuesHelp,
                      ) &&
                      at.mounted) {
                    await change(at, () => core.clearValues(id: id));
                  }
                }),
                child: Text(l.clearValuesMenu),
              ),
          ],
        ],
      ),
    );
  }

  List<Widget> _weights(L10n l) => [
    FieldGrid(
      children: [
        _num(_dl, l.gramsPerDl),
        _num(_piece, l.gramsPerPiece),
        _num(_pack, l.gramsPerPack),
        for (final (unit, n) in _others)
          _num(n, l.gramsPerUnit(core.unitName(unit: unit))),
      ],
    ),
    Align(
      alignment: Alignment.centerLeft,
      child: TextButton.icon(
        style: TextButton.styleFrom(padding: EdgeInsets.zero),
        onPressed: _addWeight,
        icon: const Icon(Ic.plus),
        label: Text(l.otherWeight),
      ),
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final d = widget.d;
    final part = widget.part;
    final filled = d.barcode != null || d.lmvId != null;
    Widget column(List<Widget> children) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: children,
    );
    return column([
      if (d.barcode != null && d.id == null)
        Padding(
          padding: const EdgeInsets.only(bottom: 14),
          child: Text(
            [
              d.barcode!,
              ?d.printedSize,
              if (d.knownValues != null && d.lmvId == null) l.prodCredit,
            ].join(' · '),
            style: context.small,
          ),
        ),
      if (part == null || part == GroceryPart.details) ..._details(l),
      if (part == GroceryPart.nutrition) ...[_sources(l), ..._values(l)],
      if (part == GroceryPart.weights) ..._weights(l),
      if (part == null) ...[
        Fold(
          size: FoldSize.small,
          title: l.valuesPer100,
          open: filled,
          child: column([
            if (d.lmvId != null)
              Padding(
                padding: const EdgeInsets.only(bottom: 14),
                child: Text(l.srcLmv, style: context.small),
              )
            else
              _sources(l),
            ..._values(l),
          ]),
        ),
        Fold(
          size: FoldSize.small,
          title: l.weightsMenu,
          open: filled,
          child: column(_weights(l)),
        ),
      ],
      SheetActions(
        main: FilledButton(onPressed: _save, child: Text(l.save)),
      ),
    ]);
  }
}
