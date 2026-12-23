import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'list_page.dart';

/// Handla: the shopping lists.
class ListsPage extends StatelessWidget {
  const ListsPage({super.key});

  Future<void> _new(BuildContext context) async {
    final id = await newList(context);
    if (id != null && context.mounted) openList(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(title: Text(l.lists)),
      floatingActionButton: FloatingActionButton.extended(
        heroTag: null,
        onPressed: () => _new(context),
        icon: const Icon(Icons.add),
        label: Text(l.newList),
      ),
      body: Loader<List<ListSummary>>(
        load: core.lists,
        builder: (context, lists) => PageList(
          maxWidth: 560,
          children: [
            if (lists.isEmpty)
              Empty(
                icon: Icons.shopping_cart_outlined,
                title: l.noLists,
                help: l.noListsHelp,
              ),
            for (final x in lists)
              ListTile(
                contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                leading: Icon(
                  x.total > 0 && x.left == 0
                      ? Icons.check_circle_outline
                      : Icons.shopping_cart_outlined,
                  color: context.colors.primary,
                ),
                title: Text(x.name),
                subtitle: Text(
                  [
                    x.total == 0
                        ? l.emptyList
                        : x.left == 0
                        ? l.allDone
                        : l.left('${x.left}'),
                    if (x.shared.isNotEmpty) l.sharedWith(x.shared.join(', ')),
                  ].join(' · '),
                  style: context.small,
                ),
                onTap: () => openList(context, x.id),
              ),
          ],
        ),
      ),
    );
  }
}
