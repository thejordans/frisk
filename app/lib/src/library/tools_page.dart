import 'package:material_ui/material_ui.dart';

import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

Future<void> openTools(BuildContext context) => Navigator.push<void>(
  context,
  MaterialPageRoute(builder: (_) => const ToolsPage()),
);

Future<void> openTool(BuildContext context, String id) => Navigator.push<void>(
  context,
  MaterialPageRoute(builder: (_) => ToolPage(id: id)),
);

/// Redskap: what we cook with, by type.
class ToolsPage extends StatefulWidget {
  const ToolsPage({super.key, this.picking = false});

  /// Chooses one for a recipe instead of opening it.
  final bool picking;

  @override
  State<ToolsPage> createState() => _ToolsPageState();
}

class _ToolsPageState extends State<ToolsPage> {
  final _q = TextEditingController();

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  void _open(String id) =>
      widget.picking ? Navigator.pop(context, id) : openTool(context, id);

  Future<void> _new() async {
    final id = await editTool(context, name: _q.text.trim());
    if (id != null && mounted) _open(id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(title: Text(widget.picking ? l.addTool : l.tools)),
      floatingActionButton: FloatingActionButton.extended(
        heroTag: null,
        onPressed: _new,
        icon: const Icon(Icons.add),
        label: Text(l.newTool),
      ),
      body: Loader<List<ToolGroup>>(
        watch: _q.text,
        load: () => core.tools(q: _q.text),
        builder: (context, groups) => PageList(
          maxWidth: 560,
          children: [
            SearchField(
              controller: _q,
              hint: l.toolSearch,
              onChanged: (_) => setState(() {}),
            ),
            if (groups.isEmpty)
              _q.text.trim().isEmpty
                  ? Empty(
                      icon: Icons.blender_outlined,
                      title: l.noTools,
                      help: l.noToolsHelp,
                    )
                  : Empty(
                      icon: Icons.search_off,
                      title: l.nothingFound(_q.text.trim()),
                    ),
            for (final g in groups) ...[
              Heading(g.name),
              for (final t in g.tools)
                ListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                  title: Text(t.name),
                  trailing: t.uses == 0
                      ? null
                      : Text(l.nRecipes(t.uses), style: context.small),
                  onTap: () => _open(t.id),
                ),
            ],
          ],
        ),
      ),
    );
  }
}

/// A tool: what is good to know about it, and the recipes that need it.
class ToolPage extends StatelessWidget {
  const ToolPage({super.key, required this.id});
  final String id;

  Future<void> _delete(BuildContext context) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    // leave first: this page must not try to show what is gone
    Navigator.pop(context);
    await core.deleteTool(id: id);
    Changes.instance.bump();
    say(
      messenger,
      l.toolRemoved,
      action: SnackBarAction(
        label: l.undo,
        onPressed: () async {
          await core.restoreTool(id: id);
          Changes.instance.bump();
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(
        actions: [
          IconButton(
            icon: const Icon(Icons.edit_outlined),
            tooltip: l.edit,
            onPressed: () => editTool(context, id: id),
          ),
          PopupMenuButton<void>(
            itemBuilder: (_) => [
              PopupMenuItem(
                onTap: () => _delete(context),
                child: Text(l.remove),
              ),
            ],
          ),
        ],
      ),
      body: Loader<ToolView>(
        load: () => core.tool(id: id),
        builder: (context, t) => PageList(
          maxWidth: 560,
          children: [
            Text(
              t.typeName,
              style: context.text.labelLarge!.copyWith(
                color: context.colors.primary,
              ),
            ),
            Semantics(
              header: true,
              child: Text(t.name, style: context.text.headlineMedium),
            ),
            if (t.note.isNotEmpty) ...[const SizedBox(height: 8), Text(t.note)],
            Heading(l.usedIn),
            if (t.recipes.isEmpty)
              Text(l.toolUnused, style: context.small)
            else
              Links(t.recipes, onTap: (id) => openRecipe(context, id)),
          ],
        ),
      ),
    );
  }
}

/// Changes a tool, or adds one (called `name`). Its id when saved.
Future<String?> editTool(
  BuildContext context, {
  String? id,
  String name = '',
}) async {
  final t = id == null
      ? ToolView(
          name: name,
          toolType: 'utensils',
          typeName: '',
          note: '',
          recipes: const [],
        )
      : await core.tool(id: id);
  if (!context.mounted) return null;
  return showAppSheet<String>(context, (_) => _ToolSheet(t));
}

class _ToolSheet extends StatefulWidget {
  const _ToolSheet(this.t);
  final ToolView t;

  @override
  State<_ToolSheet> createState() => _ToolSheetState();
}

class _ToolSheetState extends State<_ToolSheet> {
  late final _name = TextEditingController(text: widget.t.name);
  late final _note = TextEditingController(text: widget.t.note);
  late String _type = widget.t.toolType;

  /// Shown here: at the bottom of the page it would be behind the sheet.
  String? _wrong;

  @override
  void dispose() {
    _name.dispose();
    _note.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    final l = context.l10n;
    final String id;
    try {
      id = await core.saveTool(
        tool: ToolView(
          id: widget.t.id,
          name: _name.text,
          toolType: _type,
          typeName: '',
          note: _note.text,
          recipes: const [],
        ),
      );
    } catch (e) {
      if (mounted) setState(() => _wrong = problem(l, e));
      return;
    }
    Changes.instance.bump();
    if (mounted) Navigator.pop(context, id);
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
            widget.t.id == null ? l.newTool : l.editTool,
            style: context.text.titleLarge,
          ),
          const SizedBox(height: 14),
          TextField(
            controller: _name,
            autofocus: widget.t.id == null,
            textCapitalization: TextCapitalization.sentences,
            decoration: InputDecoration(labelText: l.name, errorText: _wrong),
          ),
          const SizedBox(height: 12),
          DropdownButtonFormField<String>(
            initialValue: _type,
            isExpanded: true,
            decoration: InputDecoration(labelText: l.toolType),
            items: [
              for (final g in core.toolTypes())
                DropdownMenuItem(value: g.key, child: Text(g.name)),
            ],
            onChanged: (v) => setState(() => _type = v!),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: _note,
            maxLines: null,
            textCapitalization: TextCapitalization.sentences,
            decoration: InputDecoration(
              labelText: l.noteLabel,
              hintText: l.toolNoteHint,
            ),
          ),
          const SizedBox(height: 16),
          FilledButton(onPressed: _save, child: Text(l.save)),
        ],
      ),
    );
  }
}

/// In the recipe editor: the tools it needs, and how many of each.
class ToolsField extends StatelessWidget {
  const ToolsField({super.key, required this.tools, required this.onChanged});
  final List<DraftTool> tools;
  final ValueChanged<List<DraftTool>> onChanged;

  Future<void> _add(BuildContext context) async {
    final id = await Navigator.push<String>(
      context,
      MaterialPageRoute(builder: (_) => const ToolsPage(picking: true)),
    );
    if (id == null || tools.any((t) => t.id == id)) return;
    final t = await core.tool(id: id);
    onChanged([...tools, DraftTool(id: id, name: t.name)]);
  }

  Future<void> _howMany(BuildContext context, int i) async {
    final t = tools[i];
    final n = await showAppSheet<double>(context, (_) => _HowMany(t));
    if (n == null) return;
    onChanged([
      ...tools.take(i),
      DraftTool(id: t.id, name: t.name, quantity: n == 1 ? null : n),
      ...tools.skip(i + 1),
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(l.tools, style: context.text.titleMedium),
        const SizedBox(height: 8),
        Chips(
          children: [
            for (final (i, t) in tools.indexed)
              InputChip(
                label: Text(
                  t.quantity == null
                      ? t.name
                      : '${t.name} ×${numText(t.quantity)}',
                ),
                onPressed: () => _howMany(context, i),
                deleteButtonTooltipMessage: l.remove,
                onDeleted: () =>
                    onChanged([...tools.take(i), ...tools.skip(i + 1)]),
              ),
            ActionChip(
              avatar: const Icon(Icons.add, size: 18),
              label: Text(l.addTool),
              onPressed: () => _add(context),
            ),
          ],
        ),
        const SizedBox(height: 6),
        Text(l.toolsHelp, style: context.small),
      ],
    );
  }
}

class _HowMany extends StatefulWidget {
  const _HowMany(this.t);
  final DraftTool t;

  @override
  State<_HowMany> createState() => _HowManyState();
}

class _HowManyState extends State<_HowMany> {
  late final _c = TextEditingController(text: numText(widget.t.quantity ?? 1));

  @override
  void dispose() {
    _c.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final n = core.readNumber(text: _c.text);
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(widget.t.name, style: context.text.titleLarge),
          const SizedBox(height: 14),
          NumberField(
            controller: _c,
            label: l.howMany,
            autofocus: true,
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 16),
          FilledButton(
            onPressed: n == null || n <= 0
                ? null
                : () => Navigator.pop(context, n),
            child: Text(l.ready),
          ),
        ],
      ),
    );
  }
}
