import 'package:material_ui/material_ui.dart';

import '../lists/item_sheet.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// A row in the recipe editor: a line, and which one it is while others move.
class EditRow {
  EditRow(this.line);
  DraftLine line;

  String get shown => '${line.shownAmount} ${line.shownName}'.trim();
}

/// What a line's sheet came to.
class LineResult {
  const LineResult(
    this.line, {
    this.heading,
    this.instead,
    this.another = false,
  });
  final DraftLine line;

  /// The heading it is under.
  final String? heading;

  /// It can be used in place of this one.
  final EditRow? instead;

  /// An alternative to it is to be written next.
  final bool another;
}

const emptyLine = DraftLine(
  amount: '',
  name: '',
  plural: '',
  note: '',
  alternative: false,
  shownAmount: '',
  shownName: '',
  path: '',
);

extension on DraftLine {
  DraftLine but({
    String? amount,
    String? Function()? unit,
    String? name,
    String? note,
    FreshGrocery? fresh,
    String? Function()? shopSection,
  }) => DraftLine(
    id: id,
    section: section,
    amount: amount ?? this.amount,
    unit: unit == null ? this.unit : unit(),
    name: name ?? this.name,
    plural: plural,
    note: note ?? this.note,
    groceryId: groceryId,
    recipeId: recipeId,
    fresh: fresh ?? this.fresh,
    alternative: alternative,
    shopSection: shopSection == null ? this.shopSection : shopSection(),
    shownAmount: shownAmount,
    shownName: shownName,
    path: path,
  );
}

/// An ingredient of a recipe: what it is, how much, and where. Null: nothing changed;
/// `onRemove` is called when it is to go.
Future<LineResult?> openRecipeLine(
  BuildContext context, {
  required String? recipe,
  required EditRow? row,
  required List<String> headings,
  required List<EditRow> mains,
  String? heading,
  EditRow? instead,
  VoidCallback? onRemove,
}) {
  final l = context.l10n;
  return showAppSheet<LineResult>(
    context,
    (_) => _LineForm(
      recipe: recipe,
      row: row,
      headings: headings,
      mains: [
        for (final m in mains)
          if (m != row) m,
      ],
      heading: heading,
      instead: instead,
      onRemove: onRemove,
    ),
    title: row != null
        ? row.line.shownName
        : instead != null
        ? l.addAlternative
        : l.addIngredient,
  );
}

class _LineForm extends StatefulWidget {
  const _LineForm({
    required this.recipe,
    required this.row,
    required this.headings,
    required this.mains,
    required this.heading,
    required this.instead,
    required this.onRemove,
  });
  final String? recipe;
  final EditRow? row;
  final List<String> headings;
  final List<EditRow> mains;
  final String? heading;
  final EditRow? instead;
  final VoidCallback? onRemove;

  @override
  State<_LineForm> createState() => _LineFormState();
}

/// In place of a heading's name: a new one.
const _new = '\n';

class _LineFormState extends State<_LineForm> {
  late DraftLine _l = widget.row?.line ?? emptyLine;
  late bool _searching = widget.row == null;
  late String? _heading = widget.heading;
  late EditRow? _instead = widget.instead;
  late final _amount = TextEditingController(text: _l.amount);
  late final _note = TextEditingController(text: _l.note);
  late final _name = TextEditingController(text: _l.name);
  late final _plural = TextEditingController(text: _l.fresh?.plural ?? '');
  final _q = TextEditingController();
  final _newHeading = TextEditingController();
  final _focus = FocusNode();
  List<LineHint> _hints = const [];
  String? _error;

  @override
  void dispose() {
    for (final c in [_amount, _note, _name, _plural, _q, _newHeading]) {
      c.dispose();
    }
    _focus.dispose();
    super.dispose();
  }

  /// With what is typed in the fields.
  DraftLine get _typed {
    final f = _l.fresh;
    final free = _l.groceryId == null && _l.recipeId == null && f == null;
    return _l.but(
      amount: _amount.text,
      note: _note.text,
      name: free ? _name.text : null,
      fresh: f == null
          ? null
          : FreshGrocery(
              name: _name.text,
              plural: _plural.text,
              category: f.category,
              parent: f.parent,
              color: f.color,
            ),
    );
  }

  Future<void> _search(String q) async {
    final hints = await core.lineHints(q: q, recipe: widget.recipe);
    if (mounted && _q.text == q) setState(() => _hints = hints);
  }

  Future<void> _choose(LineHint h) async {
    // an amount that can't be read is told when saving, not now
    final amount = _amount.text;
    try {
      final d = await core.chooseLine(
        line: _typed.but(amount: ''),
        hint: h,
      );
      if (!mounted) return;
      setState(() {
        _l = d;
        _searching = false;
        _name.text = d.name;
        _plural.text = d.fresh?.plural ?? '';
        if (amount.isNotEmpty) {
          _amount.text = amount;
        } else if (d.amount.isNotEmpty) {
          _amount.text = d.amount;
        }
      });
    } catch (e) {
      if (mounted) setState(() => _error = problem(context.l10n, e));
    }
  }

  void _swap() {
    setState(() {
      _searching = true;
      _q.text = _l.name;
      _q.selection = TextSelection(baseOffset: 0, extentOffset: _q.text.length);
    });
    _focus.requestFocus();
    _search(_q.text);
  }

  Future<void> _done({bool another = false}) async {
    final heading = _heading == _new ? _newHeading.text.trim() : _heading;
    if (_instead == null && _heading == _new && heading!.isEmpty) return;
    try {
      final d = await core.checkLine(line: _typed);
      if (!mounted) return;
      Navigator.pop(
        context,
        LineResult(d, heading: heading, instead: _instead, another: another),
      );
    } catch (e) {
      if (mounted) setState(() => _error = problem(context.l10n, e));
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: _searching ? _find(context) : _form(context),
  );

  List<Widget> _find(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    return [
      TextBox(
        controller: _q,
        focusNode: _focus,
        autofocus: true,
        label: l.ingredient,
        hint: l.ingredientSearch,
        onChanged: _search,
        onSubmitted: (_) {
          final first = _hints.where((h) => !h.blocked).firstOrNull;
          if (first != null) _choose(first);
        },
      ),
      const SizedBox(height: 8),
      if (q.isEmpty)
        Text(l.ingredientSearchHelp, style: context.small)
      else
        for (final h in _hints)
          switch (h.kind) {
            'new' => Hit(
              icon: Ic.plus,
              accent: true,
              title: l.newNamed(h.name),
              onTap: () => _choose(h),
            ),
            'text' => Hit(
              icon: Ic.edit,
              title: l.textNamed(h.name),
              onTap: () => _choose(h),
            ),
            _ => Hit(
              title: h.name,
              icon: h.kind == 'recipe' ? Ic.link : null,
              detail: h.blocked ? l.containsThis(h.name) : h.detail,
              value: h.kind == 'recipe' ? l.badgeRecipe : '',
              onTap: h.blocked ? null : () => _choose(h),
            ),
          },
      if (_error != null) Notice(_error!, error: true),
    ];
  }

  List<Widget> _form(BuildContext context) {
    final l = context.l10n;
    final d = _l;
    final fresh = d.fresh;
    final free = d.groceryId == null && d.recipeId == null && fresh == null;
    const gap = SizedBox(height: 16);
    return [
      if (d.groceryId != null)
        Picked(title: d.name, detail: d.path, onChange: _swap)
      else if (d.recipeId != null)
        Picked(
          icon: Ic.link,
          title: d.name,
          detail: l.subRecipeLine,
          onChange: _swap,
        )
      else if (fresh != null)
        Picked(
          icon: Ic.plus,
          title: l.newInLibrary,
          detail: l.newInLibraryHelp,
          onChange: _swap,
        )
      else
        Picked(
          icon: Ic.edit,
          title: l.justText,
          detail: l.justTextHelp,
          onChange: _swap,
        ),
      gap,
      if (fresh != null)
        ..._fresh(context, fresh)
      else if (free) ...[
        TextBox(controller: _name, label: l.nameField),
        gap,
      ],
      AmountRow(
        controller: _amount,
        clearable: true,
        onChanged: () => setState(() => _error = null),
        onStep: (dir) => setState(() {
          _error = null;
          _amount.text = core.stepAmount(
            text: _amount.text,
            unit: d.unit,
            dir: dir,
          );
        }),
        unit: d.recipeId == null ? d.unit : null,
        units: [
          if (d.recipeId == null) ...[
            (null, l.noUnit),
            for (final u in core.unitChoices()) (u.id, u.title),
          ],
        ],
        onUnit: (u) => setState(() {
          _amount.text = core.changeUnit(
            text: _amount.text,
            from: d.unit,
            to: u,
          );
          _l = d.but(unit: () => u);
        }),
      ),
      gap,
      TextBox(controller: _note, label: l.noteField, hint: l.noteHint),
      if (widget.mains.isNotEmpty) ...[
        gap,
        Field(
          l.alternativeTo,
          hint: _instead == null ? null : l.alternativeHelp,
          child: Select<EditRow?>(
            value: _instead,
            options: [
              (null, l.alternativeNone),
              for (final m in widget.mains) (m, m.shown),
            ],
            onChanged: (m) => setState(() => _instead = m),
          ),
        ),
      ],
      if (_instead == null) ...[
        gap,
        Field(
          l.underHeading,
          child: Select<String?>(
            value: _heading,
            options: [
              (null, l.noHeading),
              for (final h in widget.headings) (h, h),
              (_new, l.newHeading),
            ],
            onChanged: (h) => setState(() => _heading = h),
          ),
        ),
        if (_heading == _new) ...[
          const SizedBox(height: 8),
          TextBox(
            controller: _newHeading,
            hint: l.headingHint,
            autofocus: true,
          ),
        ],
      ],
      if (free) ...[
        gap,
        Text(l.shopSection, style: context.small),
        const SizedBox(height: 8),
        Chips(
          children: [
            for (final s in core.shopSections())
              Pick(
                s.title,
                on: d.shopSection == s.id,
                // tapped again: back to the guess
                onTap: () => setState(
                  () => _l = d.but(
                    shopSection: () => d.shopSection == s.id ? null : s.id,
                  ),
                ),
              ),
          ],
        ),
      ],
      if (_error != null) ...[gap, Notice(_error!, error: true)],
      SheetActions(
        main: FilledButton(
          onPressed: _done,
          child: Text(widget.row == null ? l.add : l.save),
        ),
        onRemove: widget.onRemove == null
            ? null
            : () {
                Navigator.pop(context);
                widget.onRemove!();
              },
      ),
      if (widget.row != null && _instead == null) ...[
        const SizedBox(height: 10),
        OutlinedButton.icon(
          onPressed: () => _done(another: true),
          icon: const Icon(Ic.plus),
          label: Text(l.addAlternative),
        ),
      ],
    ];
  }

  List<Widget> _fresh(BuildContext context, FreshGrocery f) {
    final l = context.l10n;
    final categories = core.allCategories();
    final category = categories.where((c) => c.key == f.category).firstOrNull;
    void set({String? category, LinkView? parent, String? color}) => setState(
      () => _l = _l.but(
        fresh: FreshGrocery(
          name: _name.text,
          plural: _plural.text,
          category: category ?? f.category,
          parent: parent,
          color: color,
        ),
      ),
    );
    return [
      TextBox(controller: _name, label: l.nameField),
      const SizedBox(height: 16),
      TextBox(controller: _plural, label: l.plural, hint: l.pluralHint),
      const SizedBox(height: 16),
      Field(
        l.category,
        child: Select<String>(
          value: f.category,
          options: [for (final c in categories) (c.key, c.name)],
          // what it is under, and its colour, belong to the kind
          onChanged: (c) => set(category: c),
        ),
      ),
      const SizedBox(height: 16),
      if (category?.color ?? false) ...[
        ColorPick(
          value: f.color,
          onChanged: (c) => set(parent: f.parent, color: c),
        ),
        const SizedBox(height: 16),
      ],
      Loader<List<IngredientChoice>>(
        watch: f.category,
        load: () => core.parentsIn(category: f.category),
        loading: const SizedBox.shrink(),
        builder: (context, all) => all.isEmpty
            ? const SizedBox.shrink()
            : Padding(
                padding: const EdgeInsets.only(bottom: 16),
                child: Field(
                  l.pickParent,
                  child: Select<String?>(
                    value: f.parent?.id,
                    options: [
                      (null, category?.name ?? ''),
                      for (final p in all)
                        (p.id, '${'    ' * p.depth}${p.name}'),
                    ],
                    onChanged: (id) {
                      final p = all.where((x) => x.id == id).firstOrNull;
                      set(
                        parent: p == null
                            ? null
                            : LinkView(id: p.id, title: p.name),
                        color: f.color,
                      );
                    },
                  ),
                ),
              ),
      ),
    ];
  }
}
