import 'package:material_ui/material_ui.dart';

import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'library_page.dart';
import 'manage.dart';

Future<void> openTool(BuildContext context, String id) =>
    pushPage(context, (_) => ToolPage(id: id));

/// Redskap: what we cook with, by type.
class ToolsPage extends StatefulWidget {
  const ToolsPage({super.key});

  @override
  State<ToolsPage> createState() => _ToolsPageState();
}

class _ToolsPageState extends State<ToolsPage> {
  final _q = TextEditingController();
  final _focus = FocusNode();
  final _open = <String>{};

  @override
  void dispose() {
    _q.dispose();
    _focus.dispose();
    super.dispose();
  }

  Future<void> _new() async {
    final id = await editTool(context, name: _q.text.trim());
    if (id != null && mounted) openTool(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    return Loader<List<ToolGroup>>(
      watch: q,
      load: () => core.tools(q: q),
      builder: (context, groups) => AppPage(
        part: Part.library,
        tabs: libraryTabs(l),
        title: l.tools,
        search: _focus,
        action: PageAction(l.newTool, _new),
        wide: [
          FilledButton.icon(
            onPressed: _new,
            icon: const Icon(Ic.plus),
            label: Text(l.newTool),
          ),
        ],
        head: [
          if (q.isEmpty)
            Text(
              l.toolsLede('${groups.fold(0, (n, g) => n + g.tools.length)}'),
              style: context.muted,
            ),
          const SizedBox(height: 14),
          SearchField(
            controller: _q,
            focusNode: _focus,
            hint: l.toolSearch,
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 18),
          const Divider(height: 1),
        ],
        children: [
          if (groups.isEmpty)
            q.isEmpty
                ? Empty(
                    icon: Ic.utensils,
                    title: l.noTools,
                    help: l.noToolsHelp,
                  )
                : Empty(icon: Ic.search, title: l.nothingFound(q)),
          for (final g in groups)
            Fold(
              key: ValueKey('${g.key} ${q.isEmpty}'),
              size: FoldSize.large,
              title: g.name,
              trailing: '${g.tools.length}',
              open: q.isNotEmpty || _open.contains(g.key),
              onToggle: (on) => on ? _open.add(g.key) : _open.remove(g.key),
              child: Column(
                children: [
                  for (final t in g.tools)
                    LibraryRow(
                      name: t.name,
                      count: t.uses,
                      onTap: () => openTool(context, t.id),
                    ),
                ],
              ),
            ),
        ],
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
    return Loader<ToolView>(
      load: () => core.tool(id: id),
      builder: (context, t) => AppPage(
        part: Part.library,
        maxWidth: 720,
        back: l.tools,
        onBack: () => Frame.instance.go(Part.library, tab: 1),
        tools: [
          PageTool(
            Ic.settings,
            l.manage,
            () => openManage(
              context,
              t.name,
              [(Ic.edit, l.edit, () => editTool(context, id: id))],
              remove: (l.removeToolLong, () => _delete(context)),
            ),
          ),
        ],
        head: [
          Align(alignment: Alignment.centerLeft, child: Tag(t.typeName)),
          const SizedBox(height: 8),
          PageTitle(t.name),
          if (t.note.isNotEmpty) ...[
            const SizedBox(height: 4),
            Text(t.note, style: context.muted),
          ],
        ],
        children: [
          Heading('${l.usedIn} (${t.recipes.length})'),
          if (t.recipes.isEmpty) Text(l.toolUnused, style: context.muted),
          for (final r in t.recipes)
            Hit(title: r.title, onTap: () => openRecipe(context, r.id)),
        ],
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
  final t = id == null ? _tool(name) : await core.tool(id: id);
  if (!context.mounted) return null;
  return showAppSheet<String>(
    context,
    (_) => _ToolSheet(t),
    title: id == null ? context.l10n.newTool : context.l10n.editTool,
  );
}

ToolView _tool(String name) => ToolView(
  name: name,
  toolType: 'utensils',
  typeName: '',
  note: '',
  recipes: const [],
);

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
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextBox(
          controller: _name,
          label: l.name,
          autofocus: widget.t.id == null,
        ),
        const SizedBox(height: 16),
        Field(
          l.toolType,
          child: Select<String>(
            value: _type,
            options: [for (final g in core.toolTypes()) (g.key, g.name)],
            onChanged: (v) => setState(() => _type = v),
          ),
        ),
        const SizedBox(height: 16),
        TextBox(
          controller: _note,
          label: l.noteLabel,
          hint: l.toolNoteHint,
          maxLines: null,
        ),
        if (_wrong != null) ...[
          const SizedBox(height: 14),
          Notice(_wrong!, error: true),
        ],
        SheetActions(
          main: FilledButton(onPressed: _save, child: Text(l.save)),
        ),
      ],
    );
  }
}

/// In the recipe editor: the tools it needs, and how many of each.
class ToolsField extends StatefulWidget {
  const ToolsField({super.key, required this.tools, required this.onChanged});
  final List<DraftTool> tools;
  final ValueChanged<List<DraftTool>> onChanged;

  @override
  State<ToolsField> createState() => _ToolsFieldState();
}

class _ToolsFieldState extends State<ToolsField> {
  final _q = TextEditingController();
  final _counts = <String, TextEditingController>{};
  List<ToolRow> _hits = const [];

  @override
  void dispose() {
    _q.dispose();
    for (final c in _counts.values) {
      c.dispose();
    }
    super.dispose();
  }

  Future<void> _search(String q) async {
    final groups = q.trim().isEmpty
        ? const <ToolGroup>[]
        : await core.tools(q: q);
    if (!mounted || _q.text != q) return;
    setState(
      () => _hits = [
        for (final g in groups)
          for (final t in g.tools)
            if (!widget.tools.any((x) => x.id == t.id)) t,
      ].take(8).toList(),
    );
  }

  void _add(String id, String name) {
    _q.clear();
    setState(() => _hits = const []);
    if (widget.tools.any((t) => t.id == id)) return;
    widget.onChanged([...widget.tools, DraftTool(id: id, name: name)]);
  }

  /// What is written: the one called that, else a new one.
  Future<void> _written() async {
    final name = _q.text.trim();
    if (name.isEmpty) return;
    final same = _hits.where((t) => t.name.toLowerCase() == name.toLowerCase());
    if (same.isNotEmpty) return _add(same.first.id, same.first.name);
    String? id;
    await change(
      context,
      () async => id = await core.saveTool(tool: _tool(name)),
    );
    if (id == null || !mounted) return;
    final t = await core.tool(id: id!);
    if (mounted) _add(id!, t.name);
  }

  void _count(DraftTool t, String text) {
    final n = core.readNumber(text: text);
    widget.onChanged([
      for (final x in widget.tools)
        x.id != t.id
            ? x
            : DraftTool(
                id: t.id,
                name: t.name,
                quantity: n == null || n <= 0 || n == 1 ? null : n,
              ),
    ]);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(l.toolsHelp, style: context.small),
        const SizedBox(height: 10),
        for (final t in widget.tools)
          Padding(
            padding: const EdgeInsets.only(bottom: 6),
            child: Row(
              spacing: 8,
              children: [
                Expanded(child: Text(t.name, style: context.text.labelLarge)),
                SizedBox(
                  width: 72,
                  child: Semantics(
                    label: l.toolHowMany(t.name),
                    child: TextBox(
                      controller: _counts[t.id] ??= TextEditingController(
                        text: numText(t.quantity),
                      ),
                      hint: '1',
                      keyboard: const TextInputType.numberWithOptions(
                        decimal: true,
                      ),
                      onChanged: (v) => _count(t, v),
                    ),
                  ),
                ),
                IconButton(
                  icon: const Icon(Ic.close),
                  tooltip: '${l.remove}: ${t.name}',
                  onPressed: () => widget.onChanged([
                    for (final x in widget.tools)
                      if (x.id != t.id) x,
                  ]),
                ),
              ],
            ),
          ),
        Row(
          spacing: 8,
          children: [
            Expanded(
              child: TextBox(
                controller: _q,
                hint: l.toolAdd,
                onChanged: _search,
                onSubmitted: (_) => _written(),
              ),
            ),
            OutlinedButton.icon(
              onPressed: _written,
              icon: const Icon(Ic.plus),
              label: Text(l.add),
            ),
          ],
        ),
        if (_hits.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 10),
            child: Chips(
              children: [
                for (final t in _hits)
                  ActionChip(
                    label: Text(t.name),
                    onPressed: () => _add(t.id, t.name),
                  ),
              ],
            ),
          ),
      ],
    );
  }
}
