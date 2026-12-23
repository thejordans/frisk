import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/num_value.dart';
import '../ui/widgets.dart';
import 'pick_grocery.dart';
import 'values_page.dart';

/// Edits an ingredient (null: a new one), or fills in a new product from `draft`.
/// Returns its id when saved.
Future<String?> openGroceryEditor(
  BuildContext context,
  String? id, {
  GroceryDraft? draft,
}) async {
  final GroceryDraft d;
  final List<CategoryView> categories;
  try {
    d = draft ?? await core.groceryDraft(id: id);
    categories = await core.allCategories();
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
      builder: (_) => _GroceryEditor(d, categories),
    ),
  );
}

class _GroceryEditor extends StatefulWidget {
  const _GroceryEditor(this.d, this.categories);
  final GroceryDraft d;
  final List<CategoryView> categories;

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
    final id = await navigator.push<String>(
      MaterialPageRoute(
        fullscreenDialog: true,
        builder: (_) => _GroceryEditor(d, widget.categories),
      ),
    );
    if (id != null && mounted) navigator.pop(id);
  }

  void _addWeight() {
    final left = core
        .otherWeightUnits()
        .where((u) => !_others.any((o) => o.$1 == u))
        .toList();
    showAppSheet<void>(
      context,
      (sheet) => SingleChildScrollView(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(sheet.l10n.otherWeight, style: sheet.text.titleLarge),
            const SizedBox(height: 12),
            Chips(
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
          ],
        ),
      ),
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

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    NumberField field(NumValue n, String label) =>
        NumberField(controller: n.c, label: label);
    return Scaffold(
      appBar: AppBar(
        title: Text(
          widget.d.barcode != null
              ? l.prodNew
              : widget.d.id == null
              ? l.newGrocery
              : l.editGrocery,
        ),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 12),
            child: FilledButton(onPressed: _save, child: Text(l.save)),
          ),
        ],
      ),
      body: PageList(
        maxWidth: 560,
        children: [
          if (widget.d.barcode != null)
            Padding(
              padding: const EdgeInsets.only(bottom: 12),
              child: Text(
                [
                  widget.d.barcode!,
                  ?widget.d.printedSize,
                  if (widget.d.knownValues != null && widget.d.lmvId == null)
                    l.prodCredit,
                ].join(' · '),
                style: context.small,
              ),
            ),
          if (widget.d.id == null)
            Padding(
              padding: const EdgeInsets.only(bottom: 16),
              child: widget.d.lmvId != null
                  ? Text(l.srcLmv, style: context.small)
                  : Align(
                      alignment: Alignment.centerLeft,
                      child: OutlinedButton.icon(
                        onPressed: _lmv,
                        icon: const Icon(Icons.search),
                        label: Text(l.valuesLmv),
                      ),
                    ),
            ),
          TextField(
            controller: _name,
            autofocus: widget.d.id == null && widget.d.name.isEmpty,
            textCapitalization: TextCapitalization.sentences,
            decoration: InputDecoration(labelText: l.name),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: _plural,
            textCapitalization: TextCapitalization.sentences,
            decoration: InputDecoration(
              labelText: l.plural,
              hintText: l.pluralHint,
            ),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: _brand,
            textCapitalization: TextCapitalization.words,
            decoration: InputDecoration(labelText: l.brand),
          ),
          const SizedBox(height: 12),
          DropdownButtonFormField<String>(
            initialValue: _category,
            isExpanded: true,
            decoration: InputDecoration(labelText: l.category),
            items: [
              for (final c in widget.categories)
                DropdownMenuItem(value: c.key, child: Text(c.name)),
            ],
            onChanged: (v) => setState(() {
              // a section chosen by hand stays
              if (_section == _of(_category).section) {
                _section = _of(v!).section;
              }
              _category = v!;
            }),
          ),
          if (_of(_category).color) ...[
            const SizedBox(height: 12),
            Text(l.colorTitle, style: context.small),
            const SizedBox(height: 6),
            Chips(
              children: [
                for (final (key, name) in [
                  ('red', l.colorRed),
                  ('orange', l.colorOrange),
                  ('green', l.colorGreen),
                  ('purple', l.colorPurple),
                  ('white', l.colorWhite),
                ])
                  ChoiceChip(
                    label: Text(name),
                    selected: _color == key,
                    showCheckmark: false,
                    onSelected: (on) =>
                        setState(() => _color = on ? key : null),
                  ),
              ],
            ),
          ],
          const SizedBox(height: 12),
          DropdownButtonFormField<String>(
            key: ValueKey(_section),
            initialValue: _section,
            isExpanded: true,
            decoration: InputDecoration(labelText: l.shopSection),
            items: [
              for (final s in core.shopSections())
                DropdownMenuItem(value: s.id, child: Text(s.title)),
            ],
            onChanged: (v) => setState(() => _section = v!),
          ),
          const SizedBox(height: 4),
          ListTile(
            contentPadding: EdgeInsets.zero,
            title: Text(
              _parent == null
                  ? l.noParent
                  : l.underOf(_parent!.title.toLowerCase()),
            ),
            subtitle: Text(l.parentHelp, style: context.small),
            trailing: _parent == null
                ? const Icon(Icons.chevron_right)
                : IconButton(
                    icon: const Icon(Icons.close),
                    tooltip: l.noParent,
                    onPressed: () => setState(() => _parent = null),
                  ),
            onTap: _pickParent,
          ),
          if (_parent != null)
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(l.prodKindOf(_parent!.title.toLowerCase())),
              subtitle: Text(
                l.prodKindOfHelp(_parent!.title.toLowerCase()),
                style: context.small,
              ),
              value: _isKind,
              onChanged: (on) => setState(() => _isKind = on),
            ),
          Heading(l.valuesPer100),
          FieldGrid(
            children: [
              field(_kcal, l.kcal),
              field(_fat, '${l.fat} (g)'),
              field(_satfat, '${l.satfat} (g)'),
              field(_carbs, '${l.carbs} (g)'),
              field(_sugars, '${l.sugars} (g)'),
              field(_fiber, '${l.fiber} (g)'),
              field(_protein, '${l.protein} (g)'),
              field(_salt, '${l.salt} (g)'),
              if (_category == 'drink' || (widget.d.alcoholVol ?? 0) > 0)
                field(_vol, l.alcoholVol),
            ],
          ),
          Heading(l.weights),
          FieldGrid(
            children: [
              field(_dl, l.gramsPerDl),
              field(_piece, l.gramsPerPiece),
              field(_pack, l.gramsPerPack),
              for (final (unit, n) in _others)
                field(n, l.gramsPerUnit(core.unitName(unit: unit))),
            ],
          ),
          Align(
            alignment: Alignment.centerLeft,
            child: TextButton.icon(
              onPressed: _addWeight,
              icon: const Icon(Icons.add),
              label: Text(l.otherWeight),
            ),
          ),
        ],
      ),
    );
  }
}
