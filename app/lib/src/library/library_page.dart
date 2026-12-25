import 'package:material_ui/material_ui.dart';

import '../food/food_page.dart';
import '../products/products.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'grocery_editor.dart';
import 'grocery_page.dart';
import 'manage.dart';
import 'rank_sheet.dart';

/// A kind of food to unfold, asked for from an ingredient's page.
final categoryWanted = ValueNotifier<String?>(null);

Future<void> newGrocery(BuildContext context) async {
  final id = await openGroceryEditor(context, null);
  if (id != null && context.mounted) openGrocery(context, id);
}

/// The ways to add an ingredient. Opens it when it is there.
List<Cmd> addGroceryCmds(BuildContext context) {
  final l = context.l10n;
  Future<void> open(Future<String?> found) async {
    final id = await found;
    if (id != null && context.mounted) openGrocery(context, id);
  }

  return [
    Cmd(Ic.barcode, l.addScan, () => open(scanProduct(context))),
    Cmd(Ic.cart, l.addShops, () => open(searchProducts(context, ''))),
    Cmd(Ic.edit, l.addByHand, () => newGrocery(context)),
  ];
}

/// Ingredienser: those one uses, then all of them as a tree by kind of food; or those with
/// the most or least of a nutrient.
class GroceriesPart extends StatefulWidget {
  const GroceriesPart({super.key});

  @override
  State<GroceriesPart> createState() => _GroceriesPartState();
}

class _GroceriesPartState extends State<GroceriesPart> {
  final _sections = <String>{};
  final _nodes = <String>{};
  Rank _rank = const Rank();

  /// All of those one uses, and not only the first.
  bool _allMine = false;

  @override
  void initState() {
    super.initState();
    categoryWanted.addListener(_wanted);
    _wanted();
  }

  @override
  void dispose() {
    categoryWanted.removeListener(_wanted);
    super.dispose();
  }

  void _wanted() {
    final c = categoryWanted.value;
    if (c == null) return;
    categoryWanted.value = null;
    FoodQuery.instance.clear();
    _rank = const Rank();
    _sections
      ..clear()
      ..add(c);
    if (mounted) setState(() {});
  }

  void _set(Rank r) => setState(() => _rank = r);

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final rank = _rank;
    final key = rank.nutrient;
    return Loader<Object>(
      watch: (rank, _allMine),
      load: () async => key == null
          ? (
              await core.myGroceries(limit: _allMine ? 1000 : 8),
              await core.libraryTree(q: ''),
            )
          : await core.libraryRank(
              nutrient: key,
              least: rank.least,
              perKcal: rank.perKcal,
              category: rank.category,
              q: '',
            ),
      builder: (context, data) => FoodFrame(
        Food.groceries,
        action: PageAction(l.newGrocery, null, menu: addGroceryCmds(context)),
        onFilter: () => openRank(context, rank, _set),
        picked: [
          if (key != null)
            (
              rank.least ? l.leastOf(rank.name) : l.mostOf(rank.name),
              () => _set(const Rank()),
            ),
          if (key != null && rank.perKcal)
            (l.rankPer100kcal, () => _set(rank.but(perKcal: false))),
          if (rank.category case final c?)
            (
              core.allCategories().firstWhere((x) => x.key == c).name,
              () => _set(rank.but(category: () => null)),
            ),
        ],
        slivers: switch (data) {
          (final FoodList mine, final List<LibraryGroup> groups) => [
            if (mine.count > 0) SliverToBoxAdapter(child: _mine(l, mine)),
            ..._tree(context, groups),
          ],
          _ => _ranked(context, data as List<RankRow>),
        },
      ),
    );
  }

  Widget _mine(L10n l, FoodList mine) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      FoodHead(l.yours, per: l.per100gShort, top: 0),
      for (final r in mine.rows) FoodTile(r, key: ValueKey(r.id)),
      if (mine.count > 8)
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton(
            style: TextButton.styleFrom(padding: EdgeInsets.zero),
            onPressed: () => setState(() => _allMine = !_allMine),
            child: Text(_allMine ? l.showFewer : l.showAllN('${mine.count}')),
          ),
        ),
      FoodHead(l.allGroups, per: l.per100gShort),
      const Divider(height: 1),
    ],
  );

  List<Widget> _tree(BuildContext context, List<LibraryGroup> groups) {
    final l = context.l10n;
    if (groups.isEmpty) {
      return [
        SliverToBoxAdapter(
          child: Empty(
            icon: Ic.leaf,
            title: l.noGroceries,
            help: l.noGroceriesHelp,
          ),
        ),
      ];
    }
    // only what shows is built: there may be a thousand
    final rows = <(LibraryGroup, LibraryItem?, bool? open)>[];
    for (final g in groups) {
      final open = _sections.contains(g.key);
      rows.add((g, null, open));
      if (!open) continue;
      int? shut;
      for (final (i, x) in g.items.indexed) {
        if (shut != null && x.depth > shut) continue;
        shut = null;
        final parent = i + 1 < g.items.length && g.items[i + 1].depth > x.depth;
        final shown = _nodes.contains(x.id);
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
              key: ValueKey(g.key),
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
            kcal: x.kcal,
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
          child: Empty(icon: Ic.search, title: l.noIngredientFound),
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
