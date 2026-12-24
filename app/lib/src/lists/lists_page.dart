import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'list_page.dart';

Future<void> openLists(BuildContext context) =>
    pushPage(context, (_) => const ListsPage());

/// "Ny lista", from the menu: the lists, with a name to write.
Future<void> newListPage(BuildContext context) =>
    pushPage(context, (_) => const ListsPage(naming: true));

/// Handla: the shopping lists.
class ListsPage extends StatefulWidget {
  const ListsPage({super.key, this.naming = false});
  final bool naming;

  @override
  State<ListsPage> createState() => _ListsPageState();
}

class _ListsPageState extends State<ListsPage> {
  // a list is mostly for a day
  late final _name = TextEditingController(
    text: toBeginningOfSentenceCase(
      DateFormat('EEEE d MMM').format(DateTime.now()),
    ),
  );
  final _focus = FocusNode();
  bool _byName = false;

  @override
  void initState() {
    super.initState();
    if (widget.naming) _ask();
  }

  @override
  void dispose() {
    _name.dispose();
    _focus.dispose();
    super.dispose();
  }

  /// To the name, all of it selected.
  void _ask() => WidgetsBinding.instance.addPostFrameCallback((_) {
    _focus.requestFocus();
    _name.selection = TextSelection(
      baseOffset: 0,
      extentOffset: _name.text.length,
    );
  });

  Future<void> _new() async {
    if (_name.text.trim().isEmpty) return;
    String? id;
    await change(
      context,
      () async => id = await core.saveList(name: _name.text),
    );
    if (id != null && mounted) await openList(context, id!, from: true);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<List<ListSummary>>(
      load: core.lists,
      builder: (context, lists) {
        final shown = [...lists];
        if (_byName) {
          shown.sort(
            (a, b) => a.name.toLowerCase().compareTo(b.name.toLowerCase()),
          );
        } else {
          shown.sort((a, b) => (b.edited ?? 0).compareTo(a.edited ?? 0));
        }
        return AppPage(
          part: Part.profile,
          maxWidth: 640,
          back: l.navProfile,
          onBack: () => Frame.instance.go(Part.profile),
          title: l.handla,
          floating: PageAction(l.newList, _ask),
          head: [
            if (lists.length > 1)
              Padding(
                padding: const EdgeInsets.only(bottom: 14),
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: Segmented<bool>(
                    value: _byName,
                    options: [(false, l.sortEdited), (true, l.sortName)],
                    onChanged: (v) => setState(() => _byName = v),
                  ),
                ),
              ),
            AddField(
              controller: _name,
              focusNode: _focus,
              hint: l.listName,
              onAdd: _new,
            ),
            const SizedBox(height: 18),
          ],
          children: [
            if (lists.isEmpty)
              Padding(
                padding: const EdgeInsets.symmetric(vertical: 40),
                child: Text(
                  l.listsEmpty,
                  textAlign: TextAlign.center,
                  style: context.muted,
                ),
              ),
            for (final x in shown)
              Padding(
                padding: const EdgeInsets.only(bottom: 10),
                child: ListCard(x),
              ),
          ],
        );
      },
    );
  }
}

/// A list: what is left of it, when it was changed and whom it is shared with.
class ListCard extends StatelessWidget {
  const ListCard(this.x, {super.key});
  final ListSummary x;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final done = x.total > 0 && x.left == 0;
    return Material(
      color: context.frisk.soft,
      borderRadius: radius,
      child: InkWell(
        borderRadius: radius,
        onTap: () => openList(context, x.id, from: true),
        child: Container(
          constraints: const BoxConstraints(minHeight: 72),
          padding: const EdgeInsets.fromLTRB(16, 14, 14, 14),
          child: Row(
            spacing: 14,
            children: [
              Container(
                width: 44,
                height: 44,
                decoration: BoxDecoration(
                  color: done ? context.colors.primary : context.frisk.surface,
                  borderRadius: radius,
                ),
                child: Icon(
                  done ? Ic.check : Ic.cart,
                  size: 20,
                  color: done
                      ? context.colors.onPrimary
                      : context.colors.primary,
                ),
              ),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      x.name,
                      style: context.text.titleSmall!.copyWith(fontSize: 17),
                    ),
                    Text(listDetail(l, x), style: context.small),
                    if (x.shared.isNotEmpty)
                      Padding(
                        padding: const EdgeInsets.only(top: 6),
                        child: Tag(
                          x.shared.join(', '),
                          icon: Ic.people,
                          soft: true,
                          plain: true,
                        ),
                      ),
                  ],
                ),
              ),
              Icon(Ic.chevronRight, size: 18, color: context.frisk.muted),
            ],
          ),
        ),
      ),
    );
  }
}
