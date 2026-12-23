import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import '../out/out_page.dart';
import '../products/products.dart';
import 'grocery_editor.dart';
import 'grocery_page.dart';
import 'tools_page.dart';

/// Ingredienser: the library, searched or by kind of food.
class LibraryPage extends StatefulWidget {
  const LibraryPage({super.key});

  @override
  State<LibraryPage> createState() => _LibraryPageState();
}

class _LibraryPageState extends State<LibraryPage> {
  final _q = TextEditingController();
  CategoryView? _category;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  bool get _choosing => _q.text.trim().isEmpty && _category == null;

  Future<(List<CategoryView>, List<GroceryRow>)> _load() async => _choosing
      ? (await core.categories(), <GroceryRow>[])
      : (
          <CategoryView>[],
          await core.library_(q: _q.text, category: _category?.key),
        );

  Future<void> _scan() async {
    final id = await scanProduct(context);
    if (id != null && mounted) openGrocery(context, id);
  }

  Future<void> _shops() async {
    final id = await searchProducts(context, _q.text.trim());
    if (id != null && mounted) openGrocery(context, id);
  }

  Future<void> _new() async {
    final id = await openGroceryEditor(context, null);
    if (id != null && mounted) openGrocery(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return PopScope(
      canPop: _category == null,
      onPopInvokedWithResult: (done, _) {
        if (!done) setState(() => _category = null);
      },
      child: Scaffold(
        appBar: AppBar(
          leading: _category == null
              ? null
              : IconButton(
                  icon: const Icon(Icons.arrow_back),
                  tooltip: l.back,
                  onPressed: () => setState(() => _category = null),
                ),
          title: Text(_category?.name ?? l.navLibrary),
          actions: [
            IconButton(
              icon: const Icon(Icons.barcode_reader),
              tooltip: l.scan,
              onPressed: _scan,
            ),
          ],
        ),
        floatingActionButton: FloatingActionButton.extended(
          heroTag: null,
          onPressed: _new,
          icon: const Icon(Icons.add),
          label: Text(l.newGrocery),
        ),
        body: Loader(
          watch: (_q.text, _category?.key),
          load: _load,
          builder: (context, data) {
            final (categories, rows) = data;
            final count = categories.length + rows.length;
            return LayoutBuilder(
              builder: (context, box) {
                final side = ((box.maxWidth - 640) / 2).clamp(
                  16.0,
                  double.infinity,
                );
                return ListView.builder(
                  padding: EdgeInsets.fromLTRB(side, 8, side, 96),
                  // the search box, what was found, and looking further
                  itemCount: (_choosing ? 1 : 2) + (count == 0 ? 1 : count),
                  itemBuilder: (context, i) {
                    if (i == 0) {
                      return Padding(
                        padding: const EdgeInsets.only(bottom: 8),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: [
                            SearchField(
                              controller: _q,
                              hint: l.librarySearch,
                              onChanged: (_) => setState(() {}),
                            ),
                            if (_choosing) ...[
                              const SizedBox(height: 10),
                              Chips(
                                children: [
                                  ActionChip(
                                    avatar: const Icon(
                                      Icons.storefront_outlined,
                                      size: 18,
                                    ),
                                    label: Text(l.eatingOut),
                                    onPressed: () => openOut(context),
                                  ),
                                  ActionChip(
                                    avatar: const Icon(
                                      Icons.blender_outlined,
                                      size: 18,
                                    ),
                                    label: Text(l.tools),
                                    onPressed: () => openTools(context),
                                  ),
                                ],
                              ),
                            ],
                          ],
                        ),
                      );
                    }
                    if (!_choosing && i == (count == 0 ? 2 : count + 1)) {
                      return _q.text.trim().isEmpty
                          ? const SizedBox.shrink()
                          : ShopSearchTile(q: _q.text.trim(), onTap: _shops);
                    }
                    if (count == 0) {
                      return _choosing
                          ? Empty(
                              icon: Icons.eco_outlined,
                              title: l.noGroceries,
                              help: l.noGroceriesHelp,
                            )
                          : Empty(
                              icon: Icons.search_off,
                              title: l.nothingFound(_q.text.trim()),
                            );
                    }
                    if (i <= categories.length) {
                      final c = categories[i - 1];
                      return ListTile(
                        contentPadding: const EdgeInsets.symmetric(
                          horizontal: 4,
                        ),
                        title: Text(c.name),
                        trailing: Text('${c.count}', style: context.small),
                        onTap: () => setState(() => _category = c),
                      );
                    }
                    final g = rows[i - 1 - categories.length];
                    return ListTile(
                      contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                      title: Text(g.name),
                      subtitle: Text(g.detail, style: context.small),
                      trailing: Text(
                        g.kcal == null ? '–' : l.per100(n0(g.kcal!)),
                        style: context.small,
                      ),
                      onTap: () => openGrocery(context, g.id),
                    );
                  },
                );
              },
            );
          },
        ),
      ),
    );
  }
}
