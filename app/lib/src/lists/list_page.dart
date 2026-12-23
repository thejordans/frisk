import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart' as v;
import '../sync/peers.dart';
import '../tips/tips.dart';
import '../ui/widgets.dart';

Future<void> openList(BuildContext context, String id) => Navigator.push(
  context,
  MaterialPageRoute(builder: (_) => ListPage(id: id)),
);

/// Asks for a name and makes a list; returns its id.
Future<String?> newList(BuildContext context) async {
  final l = context.l10n;
  final name = await askText(context, l.newList, label: l.listName);
  if (name == null || !context.mounted) return null;
  String? id;
  await change(context, () async => id = await core.saveList(name: name));
  return id;
}

/// Puts ingredients on a list picked, or on a new one.
Future<void> addToList(
  BuildContext context,
  Future<void> Function(String list) add,
) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  final lists = await core.lists();
  if (!context.mounted) return;
  String? id;
  if (lists.isEmpty) {
    id = await newList(context);
  } else {
    final picked = await showAppSheet<String>(
      context,
      (context) => SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(l.chooseList, style: context.text.titleLarge),
            for (final x in lists)
              ListTile(
                contentPadding: EdgeInsets.zero,
                leading: const Icon(Icons.shopping_cart_outlined),
                title: Text(x.name),
                onTap: () => Navigator.pop(context, x.id),
              ),
            ListTile(
              contentPadding: EdgeInsets.zero,
              leading: const Icon(Icons.add),
              title: Text(l.newList),
              onTap: () => Navigator.pop(context, ''),
            ),
          ],
        ),
      ),
    );
    if (!context.mounted) return;
    id = picked == '' ? await newList(context) : picked;
  }
  if (id == null || !context.mounted) return;
  final list = id;
  if (!await change(context, () => add(list))) return;
  final name = (await core.lists()).where((x) => x.id == list).first.name;
  say(messenger, l.addedToList(name));
}

class ListPage extends StatefulWidget {
  const ListPage({super.key, required this.id});
  final String id;

  @override
  State<ListPage> createState() => _ListPageState();
}

class _ListPageState extends State<ListPage> {
  final _item = TextEditingController();
  final _focus = FocusNode();

  @override
  void dispose() {
    _item.dispose();
    _focus.dispose();
    super.dispose();
  }

  Future<void> _add() async {
    final text = _item.text.trim();
    if (text.isEmpty) return;
    final ok = await change(
      context,
      () => core.addListItem(list: widget.id, text: text),
    );
    if (ok) _item.clear();
    _focus.requestFocus(); // the next thing, straight away
  }

  Future<void> _rename(v.ShoppingList list) async {
    final l = context.l10n;
    final name = await askText(
      context,
      l.renameList,
      label: l.listName,
      initial: list.name,
    );
    if (name != null && mounted) {
      await change(context, () => core.saveList(id: widget.id, name: name));
    }
  }

  Future<void> _delete(v.ShoppingList list) async {
    final l = context.l10n;
    if (!await confirm(
          context,
          l.removeList,
          help: list.shared.isEmpty ? null : l.removeSharedList,
        ) ||
        !mounted) {
      return;
    }
    Navigator.pop(context);
    await core.deleteList(id: widget.id);
    Changes.instance.bump();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<v.ShoppingList>(
      load: () => core.listView(id: widget.id),
      builder: (context, list) => Scaffold(
        appBar: AppBar(
          title: Text(list.name),
          actions: [
            PopupMenuButton<void>(
              itemBuilder: (_) => [
                PopupMenuItem(
                  onTap: () => _rename(list),
                  child: Text(l.renameList),
                ),
                PopupMenuItem(
                  onTap: () => shareListSheet(context, list.id),
                  child: Text(l.shareList),
                ),
                PopupMenuItem(
                  onTap: () => _delete(list),
                  child: Text(l.remove),
                ),
              ],
            ),
          ],
        ),
        body: PageList(
          maxWidth: 560,
          children: [
            TextField(
              controller: _item,
              focusNode: _focus,
              onSubmitted: (_) => _add(),
              textInputAction: TextInputAction.done,
              decoration: InputDecoration(
                hintText: l.addItem,
                suffixIcon: IconButton(
                  icon: const Icon(Icons.add),
                  tooltip: l.add,
                  onPressed: _add,
                ),
              ),
            ),
            if (list.shared.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Text(
                  l.sharedWith(list.shared.map((f) => f.title).join(', ')),
                  style: context.small,
                ),
              ),
            for (final c in list.choices) _Choice(c),
            if (list.sections.isEmpty && list.choices.isEmpty)
              Empty(
                icon: list.done.isEmpty
                    ? Icons.shopping_cart_outlined
                    : Icons.check_circle_outline,
                title: list.done.isEmpty ? l.emptyList : l.allDone,
              ),
            for (final s in list.sections) ...[
              Heading(s.name),
              for (final i in s.items)
                _Item(i, checked: false, key: ValueKey(i.id)),
            ],
            if (list.done.isNotEmpty) ...[
              Heading(
                l.done,
                trailing: TextButton(
                  onPressed: () =>
                      change(context, () => core.clearDone(list: list.id)),
                  child: Text(l.clearDone),
                ),
              ),
              for (final i in list.done)
                _Item(i, checked: true, key: ValueKey(i.id)),
            ],
            ListSuggestions(list: list.id),
          ],
        ),
      ),
    );
  }
}

class _Item extends StatelessWidget {
  const _Item(this.i, {required this.checked, super.key});
  final v.ListItemView i;
  final bool checked;

  @override
  Widget build(BuildContext context) => CheckboxListTile(
    contentPadding: const EdgeInsets.symmetric(horizontal: 4),
    controlAffinity: ListTileControlAffinity.leading,
    value: checked,
    onChanged: (on) =>
        change(context, () => core.checkListItem(id: i.id, checked: on!)),
    title: Text.rich(
      TextSpan(
        style: checked
            ? TextStyle(
                color: context.frisk.muted,
                decoration: TextDecoration.lineThrough,
              )
            : null,
        children: [
          TextSpan(text: i.name),
          if (i.amount.isNotEmpty)
            TextSpan(
              text: '  ${i.amount}',
              style: TextStyle(color: context.frisk.muted),
            ),
        ],
      ),
    ),
    secondary: IconButton(
      icon: const Icon(Icons.close, size: 20),
      color: context.frisk.muted,
      tooltip: '${context.l10n.remove}: ${i.name}',
      onPressed: () => change(context, () => core.removeListItem(id: i.id)),
    ),
  );
}

/// A recipe's line with alternatives: which one to buy.
class _Choice extends StatelessWidget {
  const _Choice(this.c);
  final v.ListChoiceView c;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: Panel(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(l.pickAlternative(c.recipe), style: context.text.labelLarge),
            const SizedBox(height: 8),
            Wrap(
              spacing: 8,
              runSpacing: 4,
              children: [
                for (final (n, o) in c.options.indexed)
                  ActionChip(
                    label: Text(o),
                    onPressed: () => change(
                      context,
                      () => core.pickChoice(choice: c.id, option: n),
                    ),
                  ),
                TextButton(
                  onPressed: () =>
                      change(context, () => core.pickChoice(choice: c.id)),
                  child: Text(l.pickNone),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
