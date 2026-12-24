import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../out/out_page.dart';
import '../products/products.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'grocery_editor.dart';
import 'grocery_page.dart';
import 'manage.dart';
import 'tools_page.dart';

/// Ingredienser, and beside them Redskap and Ute.
class LibraryPage extends StatelessWidget {
  const LibraryPage({super.key});

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: Frame.instance.tabs[Part.library]!,
    builder: (context, at, _) =>
        Kept(at: at, children: const [_Ingredients(), ToolsPage(), OutPage()]),
  );
}

Widget libraryTabs(L10n l) => PageTabs(Part.library, [
  (Ic.leaf, l.navLibrary),
  (Ic.utensils, l.tools),
  (Ic.pin, l.eatOut),
]);

/// A kind of food to unfold, asked for from an ingredient's page.
final categoryWanted = ValueNotifier<String?>(null);

Future<void> newGrocery(BuildContext context) async {
  final id = await openGroceryEditor(context, null);
  if (id != null && context.mounted) openGrocery(context, id);
}

/// The library as a tree by kind of food; or sorted by a nutrient.
class _Ingredients extends StatefulWidget {
  const _Ingredients();

  @override
  State<_Ingredients> createState() => _IngredientsState();
}

class _IngredientsState extends State<_Ingredients> {
  final _q = TextEditingController();
  final _focus = FocusNode();
  final _sections = <String>{};
  final _nodes = <String>{};

  /// The nutrient it is sorted by; none: the tree.
  String? _rank;
  bool _least = false, _perKcal = false;
  String? _category;

  @override
  void initState() {
    super.initState();
    categoryWanted.addListener(_wanted);
    _wanted();
  }

  @override
  void dispose() {
    categoryWanted.removeListener(_wanted);
    _q.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _wanted() {
    final c = categoryWanted.value;
    if (c == null) return;
    categoryWanted.value = null;
    _q.clear();
    _rank = null;
    _sections
      ..clear()
      ..add(c);
    if (mounted) setState(() {});
  }

  Future<void> _open(Future<String?> found) async {
    final id = await found;
    if (id != null && mounted) openGrocery(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    final rank = _rank;
    return Loader<Object>(
      watch: (q, rank, _least, _perKcal, _category),
      load: () => rank == null
          ? core.libraryTree(q: q)
          : core.libraryRank(
              nutrient: rank,
              least: _least,
              perKcal: _perKcal,
              category: _category,
              q: q,
            ),
      builder: (context, data) => AppPage(
        part: Part.library,
        tabs: libraryTabs(l),
        title: l.navLibrary,
        search: _focus,
        floating: PageAction(l.newGrocery, () => newGrocery(context)),
        wide: [
          OutlinedButton.icon(
            onPressed: () => _open(scanProduct(context)),
            icon: const Icon(Ic.barcode),
            label: Text(l.scanShort),
          ),
          OutlinedButton.icon(
            onPressed: () => _open(searchProducts(context, q)),
            icon: const Icon(Ic.cart),
            label: Text(l.findProduct),
          ),
          FilledButton.icon(
            onPressed: () => newGrocery(context),
            icon: const Icon(Ic.plus),
            label: Text(l.newGrocery),
          ),
        ],
        head: [
          if (data is List<LibraryGroup> && q.isEmpty)
            Text(
              l.libraryLede(n0(data.fold(0, (n, g) => n + g.count))),
              style: context.muted,
            ),
          const SizedBox(height: 14),
          if (context.narrow) ...[
            Chips(
              children: [
                OutlinedButton.icon(
                  onPressed: () => _open(scanProduct(context)),
                  icon: const Icon(Ic.barcode),
                  label: Text(l.scanShort),
                ),
                OutlinedButton.icon(
                  onPressed: () => _open(searchProducts(context, q)),
                  icon: const Icon(Ic.cart),
                  label: Text(l.findProduct),
                ),
              ],
            ),
            const SizedBox(height: 14),
          ],
          SearchField(
            controller: _q,
            focusNode: _focus,
            hint: l.librarySearch,
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 14),
          _controls(context),
          const SizedBox(height: 10),
          if (rank == null) const Divider(height: 1),
        ],
        slivers: data is List<LibraryGroup>
            ? _tree(context, data, all: q.isNotEmpty)
            : _ranked(context, data as List<RankRow>),
      ),
    );
  }

  Widget _controls(BuildContext context) {
    final l = context.l10n;
    Widget labelled(String label, Widget child) => Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 8,
      children: [
        Text(label, style: context.small),
        Flexible(child: child),
      ],
    );
    return Wrap(
      spacing: 12,
      runSpacing: 10,
      crossAxisAlignment: WrapCrossAlignment.center,
      children: [
        labelled(
          l.rankBy,
          Select<String?>(
            pill: true,
            value: _rank,
            options: [
              (null, l.rankNone),
              for (final x in core.sortChoices().most)
                (x.key, toBeginningOfSentenceCase(x.name)),
            ],
            onChanged: (v) => setState(() => _rank = v),
          ),
        ),
        if (_rank != null) ...[
          Segmented<bool>(
            value: _least,
            options: [(false, l.rankMost), (true, l.rankLeast)],
            onChanged: (v) => setState(() => _least = v),
          ),
          if (_rank != 'kcal')
            Segmented<bool>(
              value: _perKcal,
              options: [(false, l.rankPer100g), (true, l.rankPer100kcal)],
              onChanged: (v) => setState(() => _perKcal = v),
            ),
          labelled(
            l.rankCategory,
            Select<String?>(
              pill: true,
              value: _category,
              options: [
                (null, l.rankAll),
                for (final c in core.allCategories()) (c.key, c.name),
              ],
              onChanged: (v) => setState(() => _category = v),
            ),
          ),
          if (_perKcal && _rank != 'kcal')
            Text(l.rankPerKcalHelp, style: context.small),
        ],
      ],
    );
  }

  List<Widget> _tree(
    BuildContext context,
    List<LibraryGroup> groups, {
    required bool all,
  }) {
    final l = context.l10n;
    if (groups.isEmpty) {
      final q = _q.text.trim();
      return [
        SliverToBoxAdapter(
          child: q.isEmpty
              ? Empty(
                  icon: Ic.leaf,
                  title: l.noGroceries,
                  help: l.noGroceriesHelp,
                )
              : Column(
                  children: [
                    Empty(icon: Ic.search, title: l.nothingFound(q)),
                    ShopSearchTile(
                      q: q,
                      onTap: () => _open(searchProducts(context, q)),
                    ),
                  ],
                ),
        ),
      ];
    }
    // only what shows is built: there may be a thousand
    final rows = <(LibraryGroup, LibraryItem?, bool? open)>[];
    for (final g in groups) {
      final open = all || _sections.contains(g.key);
      rows.add((g, null, open));
      if (!open) continue;
      int? shut;
      for (final (i, x) in g.items.indexed) {
        if (shut != null && x.depth > shut) continue;
        shut = null;
        final parent = i + 1 < g.items.length && g.items[i + 1].depth > x.depth;
        final shown = all || _nodes.contains(x.id);
        if (parent && !shown) shut = x.depth;
        rows.add((g, x, parent ? shown : null));
      }
    }
    return [
      SliverList.builder(
        itemCount: rows.length,
        itemBuilder: (context, i) {
          final (g, x, open) = rows[i];
          if (x == null) {
            return Fold(
              key: ValueKey('${g.key} $all'),
              size: FoldSize.large,
              title: g.name,
              trailing: '${g.count}',
              open: open!,
              onToggle: (on) => setState(
                () => on ? _sections.add(g.key) : _sections.remove(g.key),
              ),
              child: const SizedBox.shrink(),
            );
          }
          return LibraryRow(
            key: ValueKey(x.id),
            name: x.name,
            depth: x.depth,
            brand: x.brand,
            count: x.uses,
            strong: x.hit,
            open: open,
            onFold: () =>
                setState(() => open! ? _nodes.remove(x.id) : _nodes.add(x.id)),
            onTap: () => openGrocery(context, x.id),
          );
        },
      ),
    ];
  }

  List<Widget> _ranked(BuildContext context, List<RankRow> rows) {
    final l = context.l10n;
    if (rows.isEmpty) {
      return [
        SliverToBoxAdapter(
          child: Empty(icon: Ic.search, title: l.nothingFound(_q.text.trim())),
        ),
      ];
    }
    return [
      SliverList.builder(
        itemCount: rows.length,
        itemBuilder: (context, i) {
          final r = rows[i];
          return InkWell(
            borderRadius: radius,
            onTap: () => openGrocery(context, r.id),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 9, horizontal: 4),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(
                    width: 34,
                    child: Text('${i + 1}', style: context.small),
                  ),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: 5,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                r.name,
                                style: context.text.labelLarge,
                              ),
                            ),
                            Text(r.value, style: context.text.titleSmall),
                          ],
                        ),
                        Meter(r.share),
                        Text(
                          [
                            r.category,
                            if (r.kcal != null) l.per100(n0(r.kcal!)),
                          ].join(' · '),
                          style: context.small,
                        ),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          );
        },
      ),
    ];
  }
}
