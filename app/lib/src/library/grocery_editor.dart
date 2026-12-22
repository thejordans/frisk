import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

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

/// A number with what it was: a field not touched keeps the exact stored value,
/// not the rounded one shown.
class _Num {
  _Num(this.was) : c = TextEditingController(text: numText(was));
  final double? was;
  final TextEditingController c;

  /// Null when something is typed that isn't a number.
  bool get ok => c.text.trim().isEmpty || core.readNumber(text: c.text) != null;
  double? get value =>
      c.text == numText(was) ? was : core.readNumber(text: c.text);
}

class _GroceryEditorState extends State<_GroceryEditor> {
  late final _name = TextEditingController(text: widget.d.name);
  late final _brand = TextEditingController(text: widget.d.brand);
  late String _category = widget.d.category;
  late final _kcal = _Num(widget.d.kcal);
  late final _fat = _Num(widget.d.fat);
  late final _satfat = _Num(widget.d.satfat);
  late final _carbs = _Num(widget.d.carbs);
  late final _sugars = _Num(widget.d.sugars);
  late final _fiber = _Num(widget.d.fiber);
  late final _protein = _Num(widget.d.protein);
  late final _salt = _Num(widget.d.salt);
  late final _dl = _Num(widget.d.gramsPerDl);
  late final _piece = _Num(widget.d.gramsPerPiece);
  late final _pack = _Num(widget.d.gramsPerPack);
  late final _vol = _Num(widget.d.alcoholVol);
  late bool _kindOf = widget.d.kindOf != null;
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

  @override
  void dispose() {
    _name.dispose();
    _brand.dispose();
    for (final n in _nums) {
      n.c.dispose();
    }
    super.dispose();
  }

  Future<void> _save() async {
    if (_nums.any((n) => !n.ok)) {
      say(ScaffoldMessenger.of(context), context.l10n.errValues);
      return;
    }
    String? id;
    await change(context, () async {
      id = await core.saveGrocery(
        draft: GroceryDraft(
          id: widget.d.id,
          name: _name.text,
          brand: _brand.text,
          category: _category,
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
          barcode: widget.d.barcode,
          kindOf: _kindOf ? widget.d.kindOf : null,
          offValues: widget.d.offValues,
        ),
      );
    });
    if (id != null && mounted) Navigator.pop(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    NumberField field(_Num n, String label) =>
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
                  if (widget.d.offValues != null) l.prodCredit,
                ].join(' · '),
                style: context.small,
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
            onChanged: (v) => setState(() => _category = v!),
          ),
          if (widget.d.kindOf != null)
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(l.prodKindOf(widget.d.kindOf!.title.toLowerCase())),
              subtitle: Text(
                l.prodKindOfHelp(widget.d.kindOf!.title.toLowerCase()),
                style: context.small,
              ),
              value: _kindOf,
              onChanged: (on) => setState(() => _kindOf = on),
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
              if (_category == 'drink' || widget.d.alcoholVol != null)
                field(_vol, l.alcoholVol),
            ],
          ),
          Heading(l.weights),
          FieldGrid(
            children: [
              field(_dl, l.gramsPerDl),
              field(_piece, l.gramsPerPiece),
              field(_pack, l.gramsPerPack),
            ],
          ),
        ],
      ),
    );
  }
}
