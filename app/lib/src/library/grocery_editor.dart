import 'package:material_ui/material_ui.dart';

import '../lists/item_sheet.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/form_page.dart';
import '../ui/num_value.dart';
import '../ui/widgets.dart';
import 'parts_editor.dart';
import 'pick_grocery.dart';
import 'values_page.dart';

/// Edits an ingredient (null: a new one), all of it on one page; or fills in a new product
/// from `draft`. Returns its id when saved.
Future<String?> openGroceryEditor(
  BuildContext context,
  String? id, {
  GroceryDraft? draft,
}) async {
  final GroceryDraft d;
  final MadeOf? made;
  try {
    d = draft ?? await core.groceryDraft(id: id);
    made = id == null ? null : await core.madeOf(id: id);
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  return openForm<String>(
    context,
    (_) => _GroceryEditor(d, core.allCategories(), made),
  );
}

/// Where the values come from when they aren't typed.
enum _From { typed, lmv, zero, none }

class _GroceryEditor extends StatefulWidget {
  const _GroceryEditor(this.d, this.categories, this.made);
  final GroceryDraft d;
  final List<CategoryView> categories;

  /// What one we have is made of.
  final MadeOf? made;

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

  /// Its id, also a new one's once it is saved.
  late String? _id = widget.d.id;
  late String? _known = widget.d.knownValues;
  late int? _lmvId = widget.d.lmvId;
  late _From _from = widget.d.lmvId == null ? _From.typed : _From.lmv;

  /// The values are counted from what it is made of.
  late bool _built = widget.made?.parts.isNotEmpty ?? false;
  late List<PartDraft> _parts = widget.made?.parts ?? const [];
  late final _weight = NumValue(widget.made?.weight);
  bool _busy = false;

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

  /// Those per 100 g.
  late final _per100 = [
    _kcal,
    _fat,
    _satfat,
    _carbs,
    _sugars,
    _fiber,
    _protein,
    _salt,
  ];

  String _state() => [
    for (final c in [_name, _plural, _brand, _weight.c]) c.text,
    for (final n in _nums) n.c.text,
    for (final (u, n) in _others) '$u ${n.c.text}',
    _category,
    _parent?.id,
    _isKind,
    _color,
    _section,
    _from,
    _built,
    for (final p in _parts) '${p.groceryId} ${p.amount} ${p.unit}',
  ].join('\u0000');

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

  /// A food's values in the fields, seen before they are saved.
  Future<void> _lmv() async {
    final nr = await pickLmvFood(context, q: _name.text.trim());
    if (nr == null || !mounted) return;
    final d = await core.fillFromLmv(draft: _draft, nr: nr);
    if (!mounted) return;
    setState(() {
      if (_name.text.trim().isEmpty) _name.text = d.name;
      for (final (n, v) in [
        (_kcal, d.kcal),
        (_fat, d.fat),
        (_satfat, d.satfat),
        (_carbs, d.carbs),
        (_sugars, d.sugars),
        (_fiber, d.fiber),
        (_protein, d.protein),
        (_salt, d.salt),
      ]) {
        n.set(v);
      }
      _known = d.knownValues;
      _lmvId = nr;
      _from = _From.lmv;
    });
  }

  void _empty(_From from) => setState(() {
    for (final n in _per100) {
      n.set(null);
    }
    _from = from;
  });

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
    _weight.c.dispose();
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
    id: _id,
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
    knownValues: _known,
    lmvId: _lmvId,
  );

  MadeOf get _made => MadeOf(
    id: _id ?? '',
    name: _name.text,
    parts: _parts,
    weight: _weight.value,
  );

  Future<void> _save() async {
    if (_nums.any((n) => !n.ok) ||
        _others.any((o) => !o.$2.ok) ||
        !_weight.ok) {
      say(ScaffoldMessenger.of(context), context.l10n.errValues);
      return;
    }
    setState(() => _busy = true);
    final ok = await change(context, () async {
      final had = _id;
      if (had != null) {
        // one we have: where its values come from first, then what is typed over them
        final parts = widget.made?.parts ?? const [];
        if (!_built && parts.isNotEmpty) {
          await core.saveMadeOf(
            made: MadeOf(id: had, name: _name.text, parts: const []),
          );
        }
        if (!_built && _from == _From.lmv && _lmvId != widget.d.lmvId) {
          final offer = await core.offerLmv(id: had, nr: _lmvId!);
          await core.takeValues(id: had, offer: offer);
        }
      }
      final id = _id = await core.saveGrocery(draft: _draft);
      if (_built) return core.saveMadeOf(made: _made);
      if (_from == _From.zero) return core.countAsZero(id: id);
      if (_from == _From.none && had != null) return core.clearValues(id: id);
    });
    if (!mounted) return;
    setState(() => _busy = false);
    if (ok) Navigator.pop(context, _id);
  }

  Widget _num(NumValue n, String label, {Color? dot}) => NumberField(
    controller: n.c,
    label: label,
    dot: dot,
    // something typed counts again
    onChanged: (_) {
      if (_from == _From.zero || _from == _From.none) {
        setState(() => _from = _From.typed);
      }
    },
  );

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
    Align(
      alignment: Alignment.centerLeft,
      child: Segmented<bool>(
        value: _built,
        options: [(false, l.typedValues), (true, l.countedValues)],
        onChanged: (v) => setState(() => _built = v),
      ),
    ),
    const SizedBox(height: 16),
    if (_built)
      ..._counted(l)
    else ...[
      Row(
        children: [
          Flexible(
            child: OutlinedButton.icon(
              onPressed: _lmv,
              icon: const Icon(Ic.search),
              label: Text(l.valuesLmv, overflow: TextOverflow.ellipsis),
            ),
          ),
          Builder(
            builder: (button) => IconButton(
              icon: const Icon(Ic.more),
              tooltip: l.moreToDo,
              onPressed: () => openCmds(button, [
                Cmd(Ic.minus, l.countZeroMenu, () => _empty(_From.zero)),
                Cmd(Ic.close, l.clearValuesMenu, () => _empty(_From.none)),
              ]),
            ),
          ),
        ],
      ),
      if (switch (_from) {
            _From.lmv => l.srcLmv,
            _From.zero => '${l.zeroValues}. ${l.countZeroHelp}',
            _From.none => '${l.noOwnValues}. ${l.clearValuesHelp}',
            _From.typed => null,
          }
          case final said?)
        Padding(
          padding: const EdgeInsets.only(top: 10),
          child: Text(said, style: context.small),
        ),
      const SizedBox(height: 16),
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
    ],
  ];

  List<Widget> _counted(L10n l) => [
    Text(l.madeOfHelp, style: context.small),
    const SizedBox(height: 8),
    Loader<MadeOfCount>(
      watch: (_parts, _weight.value),
      load: () => core.countMadeOf(made: _made),
      builder: (context, c) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          PartsEditor(
            parts: _parts,
            counts: c.parts,
            onChanged: (p) => setState(() => _parts = p),
          ),
          const SizedBox(height: 18),
          NumberField(
            controller: _weight.c,
            label: l.finishedWeight,
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 6),
          Text(
            [
              if (c.grams != null) l.partsWeigh(n0(c.grams!)),
              l.finishedWeightHelp,
            ].join(' '),
            style: context.small,
          ),
          if (_parts.isNotEmpty) ...[
            const SizedBox(height: 18),
            PartsTotal(
              c.kcal == null ? null : l.per100(n0(c.kcal!)),
              protein: c.protein,
              fat: c.fat,
              carbs: c.carbs,
              missing: l.errPartsValues,
            ),
          ],
        ],
      ),
    ),
  ];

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
    return FormPage(
      part: Part.food,
      food: Food.groceries,
      back: d.id == null ? l.navLibrary : d.name,
      title: d.barcode != null
          ? l.prodNew
          : d.id == null
          ? l.newGrocery
          : l.editGrocery,
      sub: d.barcode == null || d.id != null
          ? null
          : Text(
              [
                d.barcode!,
                ?d.printedSize,
                if (d.knownValues != null && d.lmvId == null) l.prodCredit,
              ].join(' · '),
              style: context.small,
            ),
      state: _state,
      onSave: _busy || (_built && _parts.isEmpty) ? null : _save,
      children: [
        ..._details(l),
        FormHead(l.valuesPer100),
        ..._values(l),
        FormHead(l.weightsMenu),
        ..._weights(l),
      ],
    );
  }
}
