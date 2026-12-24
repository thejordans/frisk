import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../library/tools_page.dart';
import '../photos/photos_field.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/movable.dart';
import '../ui/widgets.dart';
import 'insert_sheet.dart';
import 'line_sheet.dart';
import 'method_preview.dart';

/// Edits a recipe (null: a new one, called `title`). Returns its id when saved, an
/// empty string when it was deleted, null when nothing was saved.
Future<String?> openRecipeEditor(
  BuildContext context,
  String? id, {
  String title = '',
}) async {
  final RecipeDraft d;
  final List<TagCount> tags;
  try {
    d = await core.recipeDraft(id: id);
    tags = await core.recipeTags();
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  return pushPage<String>(
    context,
    (_) => _RecipeEditor(d, [for (final t in tags) t.tag], title),
  );
}

/// The ingredients under a heading; those under none have no name.
class _Block {
  _Block(this.name);
  String? name;
  final rows = <EditRow>[];
}

class _RecipeEditor extends StatefulWidget {
  const _RecipeEditor(this.d, this.known, this.called);
  final RecipeDraft d;

  /// The categories there are.
  final List<String> known;
  final String called;

  @override
  State<_RecipeEditor> createState() => _RecipeEditorState();
}

class _RecipeEditorState extends State<_RecipeEditor> {
  late final _title = TextEditingController(
    text: widget.d.title.isEmpty ? widget.called : widget.d.title,
  );
  late final _description = TextEditingController(text: widget.d.description);
  late final _servings = TextEditingController(text: widget.d.servings);
  late final _minutes = TextEditingController(
    text: widget.d.minutes?.toString() ?? '',
  );
  late final _method = TextEditingController(text: widget.d.method);
  final _newTag = TextEditingController();
  late final _tags = [...widget.d.tags];
  late final _known = {...widget.known, ...widget.d.tags}.toList()
    ..sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase()));
  late String _unit = widget.d.yieldUnit;
  late List<DraftPhoto> _photos = widget.d.photos;
  late List<DraftTool> _tools = widget.d.tools;
  final _blocks = <_Block>[];
  bool _busy = false, _preview = false;
  String? _note;

  late final _texts = [_title, _description, _servings, _minutes, _method];
  late final String _before;

  @override
  void initState() {
    super.initState();
    for (final x in widget.d.lines ?? const <DraftLine>[]) {
      _under(x.section).rows.add(EditRow(x));
    }
    if (!_blocks.any((b) => b.name == null)) _blocks.insert(0, _Block(null));
    _before = _state();
    Frame.instance.guard = _mayLeave;
  }

  @override
  void dispose() {
    if (Frame.instance.guard == _mayLeave) Frame.instance.guard = null;
    for (final c in [..._texts, _newTag]) {
      c.dispose();
    }
    super.dispose();
  }

  String _state() => [
    ..._texts.map((c) => c.text),
    _unit,
    ..._tags,
    for (final b in _blocks) ...[
      if (b.rows.isNotEmpty) b.name ?? '',
      for (final r in b.rows)
        '${r.line.hashCode} ${r.line.amount} ${r.line.name}',
    ],
    for (final t in _tools) '${t.id} ${t.quantity}',
    for (final p in _photos)
      '${p.id} ${p.blob} ${p.quarterTurns} ${p.crop?.x} ${p.crop?.y} ${p.crop?.w} ${p.crop?.h}',
  ].join('\u0000');

  Future<bool> _mayLeave() async {
    final l = context.l10n;
    return _state() == _before ||
        await confirm(context, l.discard, yes: l.discardYes);
  }

  // ---------------------------------------------------------------- ingredients

  _Block _under(String? name) =>
      _blocks.where((b) => b.name == name).firstOrNull ??
      (_blocks..add(_Block(name))).last;

  List<String> get _headings => [for (final b in _blocks) ?b.name];

  /// Each line, told where it is.
  List<DraftLine> get _lines => [
    for (final b in _blocks)
      for (final r in b.rows)
        DraftLine(
          id: r.line.id,
          section: b.name,
          amount: r.line.amount,
          unit: r.line.unit,
          name: r.line.name,
          plural: r.line.plural,
          note: r.line.note,
          groceryId: r.line.groceryId,
          recipeId: r.line.recipeId,
          fresh: r.line.fresh,
          alternative: r.line.alternative,
          shopSection: r.line.shopSection,
          shownAmount: r.line.shownAmount,
          shownName: r.line.shownName,
          path: r.line.path,
        ),
  ];

  _Block _blockOf(EditRow r) => _blocks.firstWhere((b) => b.rows.contains(r));

  /// A line with its alternatives, which follow it; an alternative alone.
  List<EditRow> _with(EditRow r) {
    if (r.line.alternative) return [r];
    final rows = _blockOf(r).rows;
    final at = rows.indexOf(r);
    return [r, ...rows.skip(at + 1).takeWhile((x) => x.line.alternative)];
  }

  /// The line an alternative can be used instead of.
  EditRow? _mainOf(EditRow r) {
    if (!r.line.alternative) return null;
    final rows = _blockOf(r).rows;
    return rows
        .take(rows.indexOf(r))
        .where((x) => !x.line.alternative)
        .lastOrNull;
  }

  static DraftLine _as(DraftLine x, {required bool alternative}) => DraftLine(
    id: x.id,
    amount: x.amount,
    unit: x.unit,
    name: x.name,
    plural: x.plural,
    note: x.note,
    groceryId: x.groceryId,
    recipeId: x.recipeId,
    fresh: x.fresh,
    alternative: alternative,
    shopSection: x.shopSection,
    shownAmount: x.shownAmount,
    shownName: x.shownName,
    path: x.path,
  );

  Future<void> _edit(EditRow? row, {String? heading, EditRow? instead}) async {
    final got = await openRecipeLine(
      context,
      recipe: widget.d.id,
      row: row,
      headings: _headings,
      mains: [
        for (final b in _blocks)
          for (final r in b.rows)
            if (!r.line.alternative) r,
      ],
      heading: row == null ? heading : _blockOf(row).name,
      instead: row == null ? instead : _mainOf(row),
      onRemove: row == null ? null : () => _remove(row),
    );
    if (got == null || !mounted) return;
    final now = row ?? EditRow(got.line);
    setState(() => _put(now, got, isNew: row == null));
    if (got.another) await _edit(null, instead: now);
  }

  void _put(EditRow r, LineResult got, {required bool isNew}) {
    final to = got.instead;
    final was = isNew ? null : _blockOf(r);
    final group = isNew ? [r] : _with(r);
    final wasAlternative = r.line.alternative;
    r.line = _as(got.line, alternative: to != null);
    if (to != null) {
      if (!isNew && wasAlternative && identical(_mainOf(r), to)) return;
      was?.rows.removeWhere(group.contains);
      final rows = _blockOf(to).rows;
      rows.insertAll(rows.indexOf(to) + _with(to).length, [
        for (final x in group) x..line = _as(x.line, alternative: true),
      ]);
      return;
    }
    final block = _under(got.heading);
    if (was == block && !wasAlternative) return;
    was?.rows.removeWhere(group.contains);
    block.rows.addAll(group);
  }

  void _remove(EditRow r) {
    final block = _blockOf(r);
    final group = _with(r);
    final at = block.rows.indexOf(r);
    final l = context.l10n;
    setState(() {
      block.rows.remove(r);
      // the first of its alternatives takes its place
      if (group.length > 1) {
        group[1].line = _as(group[1].line, alternative: false);
      }
    });
    say(
      ScaffoldMessenger.of(context),
      l.removedDish(r.line.shownName),
      action: SnackBarAction(
        label: l.undo,
        onPressed: () => setState(() {
          block.rows.insert(at.clamp(0, block.rows.length), r);
          if (group.length > 1) {
            group[1].line = _as(group[1].line, alternative: true);
          }
        }),
      ),
    );
  }

  /// Dropped over or under another line, its alternatives along with it.
  void _drop(EditRow r, EditRow on, {required bool above}) => setState(() {
    final group = _with(r);
    if (group.contains(on)) return;
    final to = on.line.alternative ? _mainOf(on) ?? on : on;
    final first = above && identical(to, on);
    _blockOf(r).rows.removeWhere(group.contains);
    final rows = _blockOf(to).rows;
    rows.insertAll(rows.indexOf(to) + (first ? 0 : _with(to).length), group);
  });

  /// One step up or down, into the next heading at the end.
  void _step(EditRow r, int dir) => setState(() {
    if (r.line.alternative) return;
    final group = _with(r);
    final block = _blockOf(r);
    final mains = [
      for (final x in block.rows)
        if (!x.line.alternative) x,
    ];
    final next = mains.indexOf(r) + dir;
    if (next >= 0 && next < mains.length) {
      final to = mains[next];
      block.rows.removeWhere(group.contains);
      block.rows.insertAll(
        block.rows.indexOf(to) + (dir < 0 ? 0 : _with(to).length),
        group,
      );
      return;
    }
    final other = _blocks.elementAtOrNull(_blocks.indexOf(block) + dir);
    if (other == null || _blocks.indexOf(block) + dir < 0) return;
    block.rows.removeWhere(group.contains);
    other.rows.insertAll(dir < 0 ? other.rows.length : 0, group);
  });

  Future<void> _heading(_Block? b) async {
    final l = context.l10n;
    final name = await showAppSheet<String>(
      context,
      (_) => _HeadingForm(
        name: b?.name,
        taken: _headings.where((h) => h != b?.name).toSet(),
      ),
      title: b == null ? l.addHeading : l.editHeading,
      width: 400,
    );
    if (name == null || !mounted) return;
    setState(() {
      if (b == null) {
        _blocks.add(_Block(name));
      } else if (name.isEmpty) {
        _blocks.remove(b);
        _under(null).rows.addAll(b.rows);
      } else {
        b.name = name;
      }
    });
  }

  void _moveBlock(_Block b, int dir) => setState(() {
    final at = _blocks.indexOf(b);
    _blocks
      ..removeAt(at)
      ..insert(at + dir, b);
  });

  // ---------------------------------------------------------------- the steps

  Future<void> _insert() async {
    final got = await openInsert(context, lines: _lines, tools: _tools);
    if (got == null || !mounted) return;
    final v = _method.value;
    final at = v.selection.isValid ? v.selection : null;
    final before = at == null ? v.text : at.textBefore(v.text);
    final after = at == null ? '' : at.textAfter(v.text);
    final text = !got.ownLines
        ? got.text
        : '${before.isEmpty || before.endsWith('\n') ? '' : '\n'}${got.text}\n';
    setState(() {
      _preview = false;
      _method.value = TextEditingValue(
        text: '$before$text$after',
        selection: TextSelection.collapsed(offset: before.length + text.length),
      );
    });
  }

  void _link() {
    final (text, n) = core.linkAmounts(
      method: _method.text,
      lines: _lines,
      tools: _tools,
    );
    setState(() {
      _method.text = text;
      _note = context.l10n.linkedN(n);
    });
  }

  // ---------------------------------------------------------------- saving

  void _tag() {
    final t = _newTag.text.trim();
    if (t.isEmpty) return;
    setState(() {
      final same = _known.where((x) => x.toLowerCase() == t.toLowerCase());
      final tag = same.firstOrNull ?? t[0].toUpperCase() + t.substring(1);
      if (!_known.contains(tag)) _known.add(tag);
      if (!_tags.contains(tag)) _tags.add(tag);
      _newTag.clear();
    });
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
          tags: _tags,
          ingredients: '',
          lines: _lines,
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

  Future<void> _leave() async {
    final navigator = Navigator.of(context);
    if (await _mayLeave()) navigator.pop();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final isNew = widget.d.id == null;
    const gap = SizedBox(height: 18);
    Widget heading(String text) => Padding(
      padding: const EdgeInsets.only(top: 26, bottom: 10),
      child: Semantics(
        header: true,
        child: Text(
          text,
          style: context.text.titleLarge!.copyWith(fontSize: 24),
        ),
      ),
    );
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (done, _) {
        if (!done) _leave();
      },
      child: AppPage(
        part: Part.recipes,
        back: isNew ? l.allRecipes : widget.d.title,
        onBack: _leave,
        title: isNew ? l.newRecipe : l.editRecipe,
        maxWidth: 980,
        floats: false,
        head: [
          _Beside(
            children: [
              TextBox(controller: _title, label: l.fTitle, autofocus: isNew),
              TextBox(
                controller: _description,
                label: l.fDescription,
                minLines: 2,
                maxLines: null,
              ),
            ],
          ),
          gap,
          _Beside(
            children: [
              TextBox(
                controller: _minutes,
                label: l.fMinutes,
                keyboard: TextInputType.number,
              ),
              Field(l.fAmount, child: _yield(context)),
            ],
          ),
          gap,
          Field(
            l.categories,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 10,
              children: [
                Chips(
                  children: [
                    for (final t in _known)
                      Pick(
                        t,
                        on: _tags.contains(t),
                        onTap: () => setState(
                          () => _tags.contains(t)
                              ? _tags.remove(t)
                              : _tags.add(t),
                        ),
                      ),
                  ],
                ),
                Align(
                  alignment: Alignment.centerLeft,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 420),
                    child: Row(
                      spacing: 8,
                      children: [
                        Expanded(
                          child: TextBox(
                            controller: _newTag,
                            hint: l.newCategory,
                            onSubmitted: (_) => _tag(),
                          ),
                        ),
                        RoundStep(
                          icon: Ic.plusBold,
                          label: l.add,
                          size: 44,
                          onTap: _tag,
                        ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
          heading(l.ingredients),
          for (final (i, b) in _blocks.indexed)
            if (b.name != null || b.rows.isNotEmpty) _block(context, i, b),
          Chips(
            children: [
              OutlinedButton.icon(
                onPressed: () => _edit(null, heading: _headings.lastOrNull),
                icon: const Icon(Ic.plus),
                label: Text(l.addIngredient),
              ),
              OutlinedButton.icon(
                onPressed: () => _heading(null),
                icon: const Icon(Ic.plus),
                label: Text(l.addHeading),
              ),
            ],
          ),
          heading(l.tools),
          ToolsField(
            tools: _tools,
            onChanged: (t) => setState(() => _tools = t),
          ),
          heading(l.method),
          ..._steps(context),
          heading(l.photosTitle),
          PhotosField(
            photos: _photos,
            onChanged: (p) => setState(() => _photos = p),
          ),
          const SizedBox(height: 32),
          Wrap(
            spacing: 10,
            runSpacing: 10,
            children: [
              FilledButton(
                onPressed: _busy ? null : _save,
                child: Text(l.save),
              ),
              OutlinedButton(onPressed: _leave, child: Text(l.cancel)),
              if (!isNew) RemoveButton(onPressed: _busy ? null : _delete),
            ],
          ),
        ],
      ),
    );
  }

  /// "4 portioner"
  Widget _yield(BuildContext context) {
    final known = core.yieldUnits();
    return Row(
      spacing: 8,
      children: [
        SizedBox(
          width: 90,
          child: TextBox(
            controller: _servings,
            hint: '4',
            keyboard: const TextInputType.numberWithOptions(decimal: true),
          ),
        ),
        Expanded(
          child: Select<String>(
            value: _unit,
            options: [
              for (final u in known) (u.id, u.title),
              // an unusual unit written as free text is kept
              if (!known.any((u) => u.id == _unit)) (_unit, _unit),
            ],
            onChanged: (v) => setState(() => _unit = v),
          ),
        ),
      ],
    );
  }

  Widget _block(BuildContext context, int at, _Block b) {
    final l = context.l10n;
    final name = b.name;
    final rows = Material(
      color: context.frisk.soft,
      borderRadius: radius,
      clipBehavior: Clip.antiAlias,
      child: Column(
        children: [
          for (final (i, r) in b.rows.indexed) ...[
            if (i > 0 && !r.line.alternative) const Divider(height: 1),
            _Row(
              r,
              key: ObjectKey(r),
              onTap: () => _edit(r),
              onStep: (dir) => _step(r, dir),
              onDrop: (x, {required above}) => _drop(x, r, above: above),
            ),
          ],
        ],
      ),
    );
    if (name == null) {
      return Padding(
        padding: const EdgeInsets.only(bottom: 12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 8,
          children: [
            if (_headings.isNotEmpty)
              Kicker(l.noHeading, color: context.frisk.muted),
            rows,
          ],
        ),
      );
    }
    return DragTarget<EditRow>(
      onWillAcceptWithDetails: (_) => b.rows.isEmpty,
      onAcceptWithDetails: (x) => setState(() {
        final group = _with(x.data);
        _blockOf(x.data).rows.removeWhere(group.contains);
        b.rows.addAll(group);
      }),
      builder: (context, over, _) => Container(
        margin: const EdgeInsets.only(bottom: 12),
        padding: const EdgeInsets.fromLTRB(10, 6, 10, 6),
        decoration: BoxDecoration(
          color: over.isEmpty ? null : context.colors.primaryContainer,
          borderRadius: radius,
          border: Border.all(color: context.frisk.line, width: 1.5),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Expanded(
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: TextButton.icon(
                      onPressed: () => _heading(b),
                      iconAlignment: IconAlignment.end,
                      style: TextButton.styleFrom(
                        padding: const EdgeInsets.symmetric(horizontal: 6),
                      ),
                      icon: Icon(Ic.edit, size: 15, color: context.frisk.muted),
                      label: Kicker(name),
                    ),
                  ),
                ),
                IconButton(
                  icon: const Icon(Ic.chevronUp),
                  tooltip: '${l.moveUp}: $name',
                  onPressed: at == 0 || _blocks[at - 1].name == null
                      ? null
                      : () => _moveBlock(b, -1),
                ),
                IconButton(
                  icon: const Icon(Ic.chevronDown),
                  tooltip: '${l.moveDown}: $name',
                  onPressed: at == _blocks.length - 1
                      ? null
                      : () => _moveBlock(b, 1),
                ),
              ],
            ),
            if (b.rows.isEmpty)
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
                child: Text(l.headingEmpty, style: context.small),
              )
            else
              rows,
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton.icon(
                onPressed: () => _edit(null, heading: name),
                icon: const Icon(Ic.plus),
                label: Text(l.addIngredient),
              ),
            ),
          ],
        ),
      ),
    );
  }

  List<Widget> _steps(BuildContext context) {
    final l = context.l10n;
    final lines = _lines;
    final none = lines.isEmpty && _tools.isEmpty;
    final shown = core.previewMethod(
      method: _method.text,
      lines: lines,
      tools: _tools,
    );
    final unknown = shown
        .expand((s) => s.steps)
        .expand((s) => s.parts)
        .where((p) => p.unknown)
        .length;
    final small = OutlinedButton.styleFrom(
      minimumSize: const Size(0, 38),
      padding: const EdgeInsets.symmetric(horizontal: 14),
      textStyle: context.text.labelMedium,
    );
    return [
      Wrap(
        spacing: 10,
        runSpacing: 10,
        crossAxisAlignment: WrapCrossAlignment.center,
        children: [
          Segmented<bool>(
            value: _preview,
            options: [
              (false, l.tabText),
              (true, unknown > 0 ? '${l.tabPreview} ($unknown)' : l.tabPreview),
            ],
            onChanged: (v) => setState(() => _preview = v),
          ),
          OutlinedButton.icon(
            style: small,
            onPressed: none ? null : _insert,
            icon: const Icon(Ic.plus, size: 16),
            label: Text(l.insertThing),
          ),
          OutlinedButton.icon(
            style: small,
            onPressed: none ? null : _link,
            icon: const Icon(Ic.link, size: 16),
            label: Text(l.linkAmounts),
          ),
        ],
      ),
      const SizedBox(height: 12),
      if (_note != null)
        Padding(
          padding: const EdgeInsets.only(bottom: 12),
          child: Notice(_note!),
        ),
      if (_preview)
        MethodPreview(shown)
      else ...[
        TextBox(
          controller: _method,
          minLines: 10,
          maxLines: null,
          keyboard: TextInputType.multiline,
          onChanged: (_) => setState(() => _note = null),
        ),
        Fold(
          size: FoldSize.small,
          title: l.howItWorks,
          child: Text(l.methodHelp, style: context.small),
        ),
      ],
    ];
  }
}

/// Beside each other when there is room, else under.
class _Beside extends StatelessWidget {
  const _Beside({required this.children});
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) => box.maxWidth < 560
        ? Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 18,
            children: children,
          )
        : Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: 18,
            children: [for (final c in children) Expanded(child: c)],
          ),
  );
}

/// An ingredient: tapped to change it, dragged to another place (or Alt and the arrows).
class _Row extends StatelessWidget {
  const _Row(
    this.r, {
    super.key,
    required this.onTap,
    required this.onStep,
    required this.onDrop,
  });
  final EditRow r;
  final VoidCallback onTap;
  final ValueChanged<int> onStep;
  final void Function(EditRow, {required bool above}) onDrop;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final x = r.line;
    final row = Semantics(
      button: true,
      customSemanticsActions: x.alternative
          ? null
          : {
              CustomSemanticsAction(label: l.moveUp): () => onStep(-1),
              CustomSemanticsAction(label: l.moveDown): () => onStep(1),
            },
      child: CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.arrowUp, alt: true): () =>
              onStep(-1),
          const SingleActivator(LogicalKeyboardKey.arrowDown, alt: true): () =>
              onStep(1),
        },
        child: InkWell(
          onTap: onTap,
          child: Container(
            constraints: const BoxConstraints(minHeight: 54),
            padding: EdgeInsets.fromLTRB(x.alternative ? 32 : 14, 8, 10, 8),
            child: Row(
              spacing: 12,
              children: [
                SizedBox(
                  width: 78,
                  child: Text(
                    [
                      if (x.alternative) l.orAlt,
                      if (x.shownAmount.isNotEmpty) x.shownAmount,
                    ].join(' '),
                    style: context.text.titleSmall!.copyWith(fontSize: 16),
                  ),
                ),
                Expanded(
                  child: Text.rich(
                    TextSpan(
                      text: x.shownName,
                      style: context.text.titleSmall!.copyWith(fontSize: 16),
                      children: [
                        if (x.note.isNotEmpty)
                          TextSpan(text: ' (${x.note})', style: context.muted),
                      ],
                    ),
                  ),
                ),
                if (x.recipeId != null)
                  Tag(l.badgeRecipe, icon: Ic.link, soft: true)
                else if (x.fresh != null)
                  Tag(l.isNew, soft: true),
              ],
            ),
          ),
        ),
      ),
    );
    return x.alternative
        ? DragTarget<EditRow>(
            onAcceptWithDetails: (y) => onDrop(y.data, above: false),
            builder: (context, _, _) => row,
          )
        : Movable<EditRow>(data: r, label: r.shown, onDrop: onDrop, child: row);
  }
}

/// A heading's name; an empty string: it is to go.
class _HeadingForm extends StatefulWidget {
  const _HeadingForm({required this.name, required this.taken});
  final String? name;
  final Set<String> taken;

  @override
  State<_HeadingForm> createState() => _HeadingFormState();
}

class _HeadingFormState extends State<_HeadingForm> {
  late final _name = TextEditingController(text: widget.name);

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final name = _name.text.trim();
    final taken = widget.taken.contains(name);
    void save() {
      if (name.isNotEmpty && !taken) Navigator.pop(context, name);
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextBox(
          controller: _name,
          autofocus: true,
          label: l.headingName,
          hint: l.headingHint,
          onChanged: (_) => setState(() {}),
          onSubmitted: (_) => save(),
        ),
        if (taken) ...[
          const SizedBox(height: 10),
          Notice(l.headingTaken, error: true),
        ],
        SheetActions(
          main: FilledButton(
            onPressed: name.isEmpty || taken ? null : save,
            child: Text(l.save),
          ),
        ),
        if (widget.name != null) ...[
          const SizedBox(height: 10),
          RemoveButton(
            label: l.removeHeading,
            onPressed: () => Navigator.pop(context, ''),
          ),
          const SizedBox(height: 8),
          Text(l.removeHeadingHelp, style: context.small),
        ],
      ],
    );
  }
}
