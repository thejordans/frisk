import 'package:material_ui/material_ui.dart';

import '../library/tools_page.dart';
import '../photos/photos_field.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// Edits a recipe as text (null: a new one). Returns its id when saved, an empty
/// string when it was deleted, null when nothing was saved.
Future<String?> openRecipeEditor(BuildContext context, String? id) async {
  final RecipeDraft d;
  try {
    d = await core.recipeDraft(id: id);
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  return Navigator.push<String>(
    context,
    MaterialPageRoute(fullscreenDialog: true, builder: (_) => _RecipeEditor(d)),
  );
}

const _units = [
  ('portion', 'portioner'),
  ('st', 'st'),
  ('skiva', 'skivor'),
  ('plat', 'plåtar'),
  ('form', 'formar'),
  ('glas', 'glas'),
  ('kopp', 'koppar'),
  ('burk', 'burkar'),
  ('l', 'liter'),
  ('dl', 'dl'),
];

class _RecipeEditor extends StatefulWidget {
  const _RecipeEditor(this.d);
  final RecipeDraft d;

  @override
  State<_RecipeEditor> createState() => _RecipeEditorState();
}

class _RecipeEditorState extends State<_RecipeEditor> {
  late final _title = TextEditingController(text: widget.d.title);
  late final _description = TextEditingController(text: widget.d.description);
  late final _servings = TextEditingController(text: widget.d.servings);
  late final _minutes = TextEditingController(
    text: widget.d.minutes?.toString() ?? '',
  );
  late final _tags = TextEditingController(text: widget.d.tags.join(', '));
  late final _ingredients = TextEditingController(text: widget.d.ingredients);
  late final _method = TextEditingController(text: widget.d.method);
  late String _unit = widget.d.yieldUnit;
  late List<DraftPhoto> _photos = widget.d.photos;
  late List<DraftTool> _tools = widget.d.tools;
  bool _busy = false;

  late final _all = [
    _title,
    _description,
    _servings,
    _minutes,
    _tags,
    _ingredients,
    _method,
  ];
  late final _before = _state();
  String _state() => [
    ..._all.map((c) => c.text),
    _unit,
    for (final t in _tools) '${t.id} ${t.quantity}',
    for (final p in _photos)
      '${p.id} ${p.blob} ${p.quarterTurns} ${p.crop?.x} ${p.crop?.y} ${p.crop?.w} ${p.crop?.h}',
  ].join('\u0000');

  @override
  void initState() {
    super.initState();
    _before; // what it was, before anything is typed
  }

  @override
  void dispose() {
    for (final c in _all) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _save() async {
    setState(() => _busy = true);
    String? id;
    await change(context, () async {
      id = await core.saveRecipe(
        draft: RecipeDraft(
          id: widget.d.id,
          title: _title.text,
          description: _description.text,
          servings: _servings.text,
          yieldUnit: _unit,
          minutes: int.tryParse(_minutes.text.trim()),
          tags: _tags.text.split(','),
          ingredients: _ingredients.text,
          method: _method.text,
          tools: _tools,
          photos: _photos,
        ),
      );
    });
    if (!mounted) return;
    setState(() => _busy = false);
    if (id != null) Navigator.pop(context, id);
  }

  Future<void> _delete() async {
    final l = context.l10n;
    final yes = await confirm(
      context,
      l.removeRecipe,
      help: l.removeRecipeHelp,
    );
    if (!yes || !mounted) return;
    final navigator = Navigator.of(context);
    // leave first: the recipe's page must not try to show what is gone
    navigator.pop('');
    await core.deleteRecipe(id: widget.d.id!);
    Changes.instance.bump();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final units = [
      ..._units,
      // an unusual unit written as free text is kept
      if (!_units.any((u) => u.$1 == _unit)) (_unit, _unit),
    ];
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
          title: Text(widget.d.id == null ? l.newRecipe : l.editRecipe),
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
          children: [
            TextField(
              controller: _title,
              autofocus: widget.d.id == null,
              textCapitalization: TextCapitalization.sentences,
              decoration: InputDecoration(labelText: l.title),
            ),
            const SizedBox(height: 12),
            TextField(
              controller: _description,
              maxLines: null,
              textCapitalization: TextCapitalization.sentences,
              decoration: InputDecoration(labelText: l.description),
            ),
            const SizedBox(height: 16),
            PhotosField(
              photos: _photos,
              onChanged: (p) => setState(() => _photos = p),
            ),
            const SizedBox(height: 16),
            FieldGrid(
              children: [
                TextField(
                  controller: _servings,
                  decoration: InputDecoration(labelText: l.servings),
                ),
                DropdownButtonFormField<String>(
                  initialValue: _unit,
                  isExpanded: true,
                  decoration: InputDecoration(labelText: l.yieldUnit),
                  items: [
                    for (final (k, name) in units)
                      DropdownMenuItem(value: k, child: Text(name)),
                  ],
                  onChanged: (v) => setState(() => _unit = v!),
                ),
                TextField(
                  controller: _minutes,
                  keyboardType: TextInputType.number,
                  decoration: InputDecoration(labelText: l.time),
                ),
              ],
            ),
            const SizedBox(height: 12),
            TextField(
              controller: _tags,
              decoration: InputDecoration(
                labelText: l.categories,
                helperText: l.categoriesHelp,
              ),
            ),
            const SizedBox(height: 16),
            TextField(
              controller: _ingredients,
              minLines: 6,
              maxLines: null,
              keyboardType: TextInputType.multiline,
              decoration: InputDecoration(
                labelText: l.ingredients,
                alignLabelWithHint: true,
                helperText: l.ingredientsHelp,
                helperMaxLines: 3,
              ),
            ),
            const SizedBox(height: 16),
            TextField(
              controller: _method,
              minLines: 6,
              maxLines: null,
              keyboardType: TextInputType.multiline,
              textCapitalization: TextCapitalization.sentences,
              decoration: InputDecoration(
                labelText: l.method,
                alignLabelWithHint: true,
                helperText: l.methodHelp,
                helperMaxLines: 3,
              ),
            ),
            const SizedBox(height: 20),
            ToolsField(
              tools: _tools,
              onChanged: (t) => setState(() => _tools = t),
            ),
            if (widget.d.id != null) ...[
              const SizedBox(height: 24),
              TextButton.icon(
                onPressed: _busy ? null : _delete,
                icon: const Icon(Icons.delete_outline),
                label: Text(l.remove),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
