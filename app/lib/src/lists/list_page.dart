import 'dart:convert';

import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart' as v;
import '../sync/peers.dart';
import '../tips/tips.dart';
import '../ui/hints.dart';
import '../ui/widgets.dart';
import 'item_sheet.dart';
import 'lists_page.dart';

/// `from`: the page of all lists is the one behind.
Future<void> openList(BuildContext context, String id, {bool from = false}) =>
    pushPage(context, (_) => ListPage(id: id, from: from));

/// "3 kvar av 12 · Ändrad idag 11:25"
String listDetail(L10n l, v.ListSummary x) => [
  x.total == 0
      ? l.emptyList
      : x.left == 0
      ? l.listDone
      : l.leftOf('${x.left}', '${x.total}'),
  if (x.edited != null) l.changedAt(whenText(l, x.edited!)),
].join(' · ');

/// Puts ingredients on a list picked, or on a new one, called `name` unless another is
/// written.
Future<void> addToList(
  BuildContext context,
  Future<void> Function(String list) add, {
  String name = '',
}) {
  final title = ValueNotifier(context.l10n.chooseList);
  return showAppSheet<void>(
    context,
    (_) => _ToList(add, name, title),
    live: title,
  );
}

class _ToList extends StatefulWidget {
  const _ToList(this.add, this.name, this.title);
  final Future<void> Function(String list) add;
  final String name;
  final ValueNotifier<String> title;

  @override
  State<_ToList> createState() => _ToListState();
}

class _ToListState extends State<_ToList> {
  late final _name = TextEditingController(text: widget.name);

  /// Where it went.
  String? _done;

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  Future<void> _to(String id, String name) async {
    if (!await change(context, () => widget.add(id)) || !mounted) return;
    widget.title.value = name;
    setState(() => _done = id);
  }

  Future<void> _new() async {
    final name = _name.text.trim();
    if (name.isEmpty) return;
    String? id;
    await change(context, () async => id = await core.saveList(name: name));
    if (id != null && mounted) await _to(id!, name);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final done = _done;
    if (done != null) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Notice(l.addedToList(widget.title.value)),
          SheetActions(
            main: FilledButton.icon(
              onPressed: () {
                Navigator.pop(context);
                openList(Frame.instance.navigator.currentContext!, done);
              },
              icon: const Icon(Ic.cart),
              label: Text(l.showList),
            ),
            other: OutlinedButton(
              onPressed: () => Navigator.pop(context),
              child: Text(l.close),
            ),
          ),
        ],
      );
    }
    return Loader<List<v.ListSummary>>(
      load: core.lists,
      builder: (context, lists) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final x in lists)
            ChoiceRow(
              icon: Ic.cart,
              title: x.name,
              detail: listDetail(l, x),
              trailing: x.shared.isEmpty
                  ? null
                  : Icon(Ic.people, color: context.frisk.muted),
              onTap: () => _to(x.id, x.name),
            ),
          const SizedBox(height: 12),
          AddField(controller: _name, hint: l.newList, onAdd: _new),
        ],
      ),
    );
  }
}

class ListPage extends StatefulWidget {
  const ListPage({super.key, required this.id, this.from = false});
  final String id;
  final bool from;

  @override
  State<ListPage> createState() => _ListPageState();
}

class _ListPageState extends State<ListPage> {
  final _item = TextEditingController();
  final _focus = FocusNode();
  List<v.LineHint> _hints = const [];

  /// What was put on it just now: its id, and how it was written.
  (String, String)? _added;

  /// The shop's sections folded away, on every list on this device.
  Set<String> _folded = {};

  @override
  void initState() {
    super.initState();
    core.choice(key: 'aisles').then((s) {
      if (s == null || !mounted) return;
      setState(() => _folded = (jsonDecode(s) as List).cast<String>().toSet());
    });
  }

  @override
  void dispose() {
    _item.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _fold(String section, bool open) {
    setState(() => open ? _folded.remove(section) : _folded.add(section));
    core.setChoice(key: 'aisles', value: jsonEncode(_folded.toList()));
  }

  Future<void> _typed(String q) async {
    final hints = await core.itemHints(typed: q);
    if (mounted && _item.text == q) setState(() => _hints = hints);
  }

  Future<void> _add([String? written]) async {
    final text = (written ?? _item.text).trim();
    if (text.isEmpty) return;
    String? id;
    final ok = await change(
      context,
      () async => id = await core.addListItem(list: widget.id, text: text),
    );
    if (!ok || !mounted) return;
    setState(() {
      if (written == null || _hints.isNotEmpty) _item.clear();
      _hints = const [];
      _added = id == null || id!.isEmpty ? null : (id!, text);
    });
  }

  void _settings(v.ShoppingList list) => showAppSheet<void>(
    context,
    (_) => _Settings(list),
    title: context.l10n.settings,
  );

  Future<void> _fromCollection() async {
    final l = context.l10n;
    final id = await showAppSheet<String>(
      context,
      (context) => Loader<List<v.CollectionSummary>>(
        load: () => core.collections(today: today()),
        builder: (context, all) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (all.isEmpty) Text(l.noCollectionsYet, style: context.small),
            for (final c in all)
              ChoiceRow(
                icon: c.byDay ? Ic.calendar : Ic.bookmark,
                title: c.name,
                detail: c.byDay ? l.nDishes(c.count) : l.nRecipes(c.count),
                onTap: () => Navigator.pop(context, c.id),
              ),
          ],
        ),
      ),
      title: l.fromCollection,
    );
    if (id == null || !mounted) return;
    await change(
      context,
      () => core.addCollectionToList(list: widget.id, collection: id),
    );
  }

  Future<void> _clear() async {
    if (await confirm(context, context.l10n.clearListAsk) && mounted) {
      await change(context, () => core.clearList(list: widget.id));
      if (mounted) setState(() => _added = null);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final added = _added;
    return Loader<v.ShoppingList>(
      load: () => core.listView(id: widget.id),
      builder: (context, list) => AppPage(
        part: Part.profile,
        id: 'list/${list.id}',
        maxWidth: 640,
        back: l.allLists,
        onBack: () => widget.from
            ? Navigator.pop(context)
            : Navigator.pushReplacement(
                context,
                MaterialPageRoute<void>(builder: (_) => const ListsPage()),
              ),
        title: list.name,
        sub: Wrap(
          spacing: 10,
          runSpacing: 4,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: [
            if (list.edited != null)
              Text(
                l.changedAt(whenText(l, list.edited!)),
                style: context.small,
              ),
            if (list.shared.isNotEmpty)
              Tag(
                l.sharedWith(list.shared.map((f) => f.title).join(', ')),
                icon: Ic.people,
                soft: true,
                plain: true,
              ),
          ],
        ),
        tools: [
          PageTool(Ic.settings, l.settings, () => _settings(list), quiet: true),
        ],
        floats: false,
        head: [
          Align(
            alignment: context.narrow ? Alignment.center : Alignment.centerLeft,
            child: SizedBox(
              width: context.narrow ? double.infinity : null,
              child: OutlinedButton.icon(
                style: context.narrow
                    ? OutlinedButton.styleFrom(minimumSize: const Size(0, 52))
                    : null,
                onPressed: _fromCollection,
                icon: const Icon(Ic.bookmark),
                label: Text(l.fromCollection),
              ),
            ),
          ),
          const SizedBox(height: 14),
          if (added != null)
            Padding(
              padding: const EdgeInsets.only(bottom: 14),
              child: Notice(
                l.addedOne(added.$2),
                action: TextButton(
                  onPressed: () => openItem(context, added.$1),
                  child: Text(l.changeIt),
                ),
              ),
            ),
          ListSuggestions(list: list.id, onAdd: _add),
          HintBox(
            hints: [
              for (final h in _hints)
                Hint(h.name, () => _add(h.name), detail: h.detail),
            ],
            child: AddField(
              controller: _item,
              focusNode: _focus,
              hint: l.addItemHint,
              onChanged: _typed,
              onAdd: _add,
            ),
          ),
          const SizedBox(height: 8),
        ],
        children: [
          if (list.choices.isNotEmpty) _Choices(list.choices),
          if (list.sections.isEmpty && list.choices.isEmpty)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 40),
              child: Text(
                l.listEmptyNow,
                textAlign: TextAlign.center,
                style: context.muted,
              ),
            )
          else if (list.sections.isNotEmpty)
            Text(l.itemsLeft('${list.left}'), style: context.small),
          for (final s in list.sections)
            Padding(
              padding: const EdgeInsets.only(top: 10),
              child: Fold(
                key: ValueKey('${s.name} ${_folded.contains(s.name)}'),
                title: s.name,
                trailing: switch (s.items.where((i) => !i.checked).length) {
                  0 => '✓',
                  final n => '$n',
                },
                open: !_folded.contains(s.name),
                onToggle: (open) => _fold(s.name, open),
                child: Material(
                  color: context.frisk.soft,
                  borderRadius: radius,
                  clipBehavior: Clip.antiAlias,
                  child: Column(
                    children: [
                      for (final (n, i) in s.items.indexed) ...[
                        if (n > 0) const Divider(height: 1),
                        _Item(i, key: ValueKey(i.id)),
                      ],
                    ],
                  ),
                ),
              ),
            ),
          if (list.sections.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(top: 24),
              child: Wrap(
                spacing: 10,
                runSpacing: 10,
                children: [
                  if (list.ticked > 0)
                    OutlinedButton.icon(
                      onPressed: () =>
                          change(context, () => core.clearDone(list: list.id)),
                      icon: const Icon(Ic.check),
                      label: Text(l.clearTicked('${list.ticked}')),
                    ),
                  RemoveButton(onPressed: _clear, label: l.clearList),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

/// Its name, whom it is shared with, and taking it away.
class _Settings extends StatefulWidget {
  const _Settings(this.list);
  final v.ShoppingList list;

  @override
  State<_Settings> createState() => _SettingsState();
}

class _SettingsState extends State<_Settings> {
  late final _name = TextEditingController(text: widget.list.name);

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    final ok = await change(
      context,
      () => core.saveList(id: widget.list.id, name: _name.text),
    );
    if (ok && mounted) Navigator.pop(context);
  }

  Future<void> _delete() async {
    final l = context.l10n;
    if (!await confirm(
          context,
          l.removeList,
          help: widget.list.shared.isEmpty ? null : l.removeShared,
        ) ||
        !mounted) {
      return;
    }
    // leave first: the page must not try to show what is gone
    Navigator.pop(context);
    Frame.instance.navigator.currentState!.pop();
    await core.deleteList(id: widget.list.id);
    Changes.instance.bump();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextBox(controller: _name, label: l.listName),
        const SizedBox(height: 18),
        ShareWith(widget.list.id),
        SheetActions(
          main: FilledButton(onPressed: _save, child: Text(l.save)),
          other: RemoveButton(onPressed: _delete, label: l.removeListLong),
        ),
      ],
    );
  }
}

/// Something to buy: a tap ticks it, and it stays where it is.
class _Item extends StatelessWidget {
  const _Item(this.i, {super.key});
  final v.ListItemView i;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final done = i.checked;
    final muted = context.frisk.muted;
    return Row(
      children: [
        Expanded(
          child: Semantics(
            checked: done,
            child: InkWell(
              onTap: () => change(
                context,
                () => core.checkListItem(id: i.id, checked: !done),
              ),
              child: Container(
                constraints: const BoxConstraints(minHeight: 60),
                padding: const EdgeInsets.fromLTRB(16, 8, 4, 8),
                child: Row(
                  spacing: 14,
                  children: [
                    Container(
                      width: 28,
                      height: 28,
                      alignment: Alignment.center,
                      decoration: BoxDecoration(
                        color: done ? context.colors.primary : null,
                        borderRadius: BorderRadius.circular(8),
                        border: Border.all(
                          color: done ? context.colors.primary : muted,
                          width: 2,
                        ),
                      ),
                      child: done
                          ? Icon(
                              Ic.checkBold,
                              size: 17,
                              color: context.colors.onPrimary,
                            )
                          : null,
                    ),
                    Expanded(
                      child: Text(
                        i.name,
                        style: TextStyle(
                          fontSize: 18,
                          fontWeight: FontWeight.w600,
                          color: done ? muted : null,
                          decoration: done ? TextDecoration.lineThrough : null,
                        ),
                      ),
                    ),
                    if (i.amount.isNotEmpty)
                      Text(
                        i.amount,
                        style: context.even(
                          context.text.titleSmall!.copyWith(
                            fontSize: 18,
                            height: 1.45,
                            color: muted,
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
        IconButton(
          icon: const Icon(Ic.more),
          color: muted,
          tooltip: l.itemOptions(i.name),
          onPressed: () => openItem(context, i.id),
        ),
        const SizedBox(width: 4),
      ],
    );
  }
}

/// Recipes' lines with alternatives: which one to buy.
class _Choices extends StatelessWidget {
  const _Choices(this.all);
  final List<v.ListChoiceView> all;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Padding(
      padding: const EdgeInsets.only(bottom: 14),
      child: Panel(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              '${l.chooseAlternatives} (${all.length})',
              style: context.text.titleSmall!.copyWith(fontSize: 17),
            ),
            Text(l.chooseAlternativesHelp, style: context.small),
            for (final c in all) _Choice(c, key: ValueKey(c.id)),
          ],
        ),
      ),
    );
  }
}

class _Choice extends StatefulWidget {
  const _Choice(this.c, {super.key});
  final v.ListChoiceView c;

  @override
  State<_Choice> createState() => _ChoiceState();
}

class _ChoiceState extends State<_Choice> {
  bool _all = true;

  Future<void> _pick(int? option) => change(
    context,
    () => core.pickChoice(
      choice: widget.c.id,
      option: option,
      all: _all && widget.c.same.isNotEmpty,
    ),
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final c = widget.c;
    return Padding(
      padding: const EdgeInsets.only(top: 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 8,
        children: [
          Text(c.recipe, style: context.small),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              for (final (n, o) in c.options.indexed) ...[
                if (n > 0) Text(l.orAlt, style: context.small),
                ActionChip(
                  avatar: Icon(
                    Ic.plus,
                    size: 16,
                    color: context.colors.onSurface,
                  ),
                  label: Text(o),
                  onPressed: () => _pick(n),
                ),
              ],
              TextButton(onPressed: () => _pick(null), child: Text(l.pickNone)),
            ],
          ),
          if (c.same.isNotEmpty)
            CheckRow(
              l.sameChoice(c.same.length, c.same.first),
              on: _all,
              onChanged: (on) => setState(() => _all = on),
            ),
        ],
      ),
    );
  }
}
