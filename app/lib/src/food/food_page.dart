import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import '../library/grocery_page.dart';
import '../library/library_page.dart';
import '../library/tools_page.dart';
import '../out/dish_page.dart';
import '../out/out_page.dart';
import '../products/products.dart';
import '../recipes/recipe_page.dart';
import '../recipes/recipes_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'plan_page.dart';

String foodName(L10n l, Food f) => switch (f) {
  Food.recipes => l.navRecipes,
  Food.groceries => l.navLibrary,
  Food.out => l.eatOut,
  Food.plan => l.navPlan,
};

/// Mat: everything one can eat, in four parts with one search.
class FoodPage extends StatelessWidget {
  const FoodPage({super.key});

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: Frame.instance.tabs[Part.food]!,
    builder: (context, at, _) => Kept(
      at: at,
      children: const [RecipesPart(), GroceriesPart(), OutPart(), PlanPart()],
    ),
  );
}

/// What is searched for in Mat: the same in all its parts, whichever shows.
class FoodQuery extends ChangeNotifier {
  FoodQuery._() {
    text.addListener(_typed);
    Changes.instance.addListener(_find);
  }
  static final instance = FoodQuery._();

  final text = TextEditingController();
  String _q = '';
  int _turn = 0;

  /// What was found, for what was typed a moment ago until the new answer is here.
  FoodSearch? found;

  /// Only this part of what was found; none: all of them.
  Food? only;

  bool get on => _q.isNotEmpty;
  String get q => _q;

  void _typed() {
    final q = text.text.trim();
    if (q == _q) return;
    _q = q;
    if (q.isEmpty) {
      only = null;
      found = null;
    }
    notifyListeners();
    _find();
  }

  Future<void> _find() async {
    final turn = ++_turn;
    if (!on) return;
    final f = await core.foodSearch(q: _q);
    if (turn != _turn) return;
    found = f;
    // none where it was looked for: then what there is elsewhere
    if (switch (only) {
          Food.recipes => f.recipes.count,
          Food.groceries => f.groceries.count,
          Food.out => f.out.count,
          _ => 1,
        } ==
        0) {
      only = null;
    }
    notifyListeners();
  }

  void show(Food? f) {
    only = f;
    notifyListeners();
  }

  void clear() => text.clear();
}

/// A part of Mat: the search, the parts and the filter over it; what is found in its
/// place while something is searched for.
class FoodFrame extends StatefulWidget {
  const FoodFrame(
    this.food, {
    super.key,
    required this.slivers,
    this.action,
    this.onFilter,
    this.picked = const [],
    this.tag,
    this.controller,
    this.bleed = false,
    this.maxWidth = 760,
  });
  final Food food;
  final List<Widget> slivers;
  final PageAction? action;
  final VoidCallback? onFilter;

  /// The filters that are on: a tap takes one away.
  final List<(String, VoidCallback)> picked;

  /// The category shown, for the dice.
  final String? tag;
  final ScrollController? controller;
  final bool bleed;
  final double maxWidth;

  /// How much of the top of a phone the search and the parts cover while scrolling.
  static double pinned(BuildContext context) =>
      _Bar.rowTop(MediaQuery.viewPaddingOf(context).top) + 104;

  @override
  State<FoodFrame> createState() => _FoodFrameState();
}

class _FoodFrameState extends State<FoodFrame> {
  final _focus = FocusNode();

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
  }

  Future<void> _scan() async {
    final id = await scanProduct(context);
    if (id != null && mounted) openGrocery(context, id);
  }

  List<Cmd> _more(L10n l) => [
    Cmd(
      Ic.dice,
      widget.tag == null ? l.random : l.randomIn(widget.tag!),
      () => rollRecipe(context, tag: widget.tag),
    ),
    Cmd(Ic.sparkle, l.suggest, () => rollRecipe(context, smart: true)),
    Cmd(
      Ic.utensils,
      l.tools,
      () => pushPage(context, (_) => const ToolsPage()),
    ),
  ];

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final query = FoodQuery.instance;
    final narrow = context.narrow;
    return ListenableBuilder(
      listenable: Listenable.merge([query, Frame.instance.folded]),
      builder: (context, _) {
        final search = SearchField(
          controller: query.text,
          focusNode: _focus,
          hint: l.foodSearch,
          onChanged: (_) {},
          trailing: IconButton(
            icon: const Icon(Ic.barcode),
            color: context.frisk.muted,
            tooltip: l.scan,
            onPressed: _scan,
          ),
        );
        final tabs = PageTabs(
          names: [for (final f in Food.values) foodName(l, f)],
          at: query.on ? query.only?.index : widget.food.index,
          counts: [
            if (query.found case final f? when query.on) ...[
              f.recipes.count,
              f.groceries.count,
              f.out.count,
            ],
          ],
          onTap: (i) {
            final f = Food.values[i];
            if (query.on && f != Food.plan) {
              return query.show(query.only == f ? null : f);
            }
            query.clear();
            Frame.instance.tabs[Part.food]!.value = i;
          },
        );
        final filter = widget.onFilter == null || query.on
            ? null
            : _FilterButton(widget.picked.length, onTap: widget.onFilter!);
        final chips = widget.picked.isEmpty || query.on
            ? null
            : Padding(
                padding: const EdgeInsets.only(bottom: 14),
                child: Chips(
                  children: [
                    for (final (name, off) in widget.picked)
                      InputChip(
                        label: Text(name),
                        selected: true,
                        showCheckmark: false,
                        onPressed: off,
                        onDeleted: off,
                      ),
                  ],
                ),
              );
        return AppPage(
          part: Part.food,
          food: widget.food,
          title: narrow
              ? null
              : query.on
              ? l.navFood
              : foodName(l, widget.food),
          bar: !narrow
              ? null
              : SliverPersistentHeader(
                  pinned: true,
                  delegate: _Bar(
                    safe: MediaQuery.viewPaddingOf(context).top,
                    title: l.navFood,
                    more: _more(l),
                    moreLabel: l.moreToDo,
                    search: search,
                    filter: filter,
                    tabs: tabs,
                  ),
                ),
          tools: narrow ? const [] : [PageTool.more(l.moreToDo, _more(l))],
          action: widget.action,
          maxWidth: query.on ? 760 : widget.maxWidth,
          bleed: widget.bleed && !query.on,
          controller: widget.controller,
          head: [
            if (!narrow) ...[
              Row(
                spacing: 10,
                children: [
                  Flexible(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 620),
                      child: search,
                    ),
                  ),
                  ?filter,
                ],
              ),
              const SizedBox(height: 18),
              if (Frame.instance.folded.value || query.on) ...[
                Align(alignment: Alignment.centerLeft, child: tabs),
                const SizedBox(height: 12),
              ],
            ],
            ?chips,
          ],
          slivers: query.on
              ? [SliverToBoxAdapter(child: _Results(query))]
              : widget.slivers,
        );
      },
    );
  }
}

/// "Filtrera", round on a phone, with how many are on.
class _FilterButton extends StatelessWidget {
  const _FilterButton(this.count, {required this.onTap});
  final int count;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    if (!context.narrow) {
      return OutlinedButton.icon(
        onPressed: onTap,
        icon: const Icon(Ic.filter),
        label: Row(
          spacing: 6,
          children: [Text(l.filter), if (count > 0) CountDot(count)],
        ),
      );
    }
    return Stack(
      clipBehavior: Clip.none,
      children: [
        IconButton.outlined(
          icon: const Icon(Ic.filter),
          tooltip: l.filter,
          onPressed: onTap,
          constraints: const BoxConstraints.tightFor(width: 48, height: 48),
          style: IconButton.styleFrom(
            backgroundColor: context.frisk.surface,
            foregroundColor: context.colors.onSurface,
            side: BorderSide(color: context.frisk.line, width: 1.5),
          ),
        ),
        if (count > 0)
          Positioned(
            top: -2,
            right: -2,
            child: IgnorePointer(child: CountDot(count)),
          ),
      ],
    );
  }
}

/// The top of Mat on a phone. The title scrolls away; the search moves up beside the menu
/// button and stays there with the parts under it.
class _Bar extends SliverPersistentHeaderDelegate {
  _Bar({
    required this.safe,
    required this.title,
    required this.more,
    required this.moreLabel,
    required this.search,
    required this.filter,
    required this.tabs,
  });
  final double safe;
  final String title, moreLabel;
  final List<Cmd> more;
  final Widget search, tabs;
  final Widget? filter;

  static const _row = 48.0, _tabs = 40.0, _title = 46.0;

  /// Where the menu button is, and the search when it has moved up.
  static double rowTop(double safe) => math.max(10, safe);

  @override
  double get minExtent => rowTop(safe) + _row + 8 + _tabs + 8;
  @override
  double get maxExtent => safe + 70 + _title + 6 + _row + 8 + _tabs + 18;

  @override
  Widget build(BuildContext context, double shrink, bool overlaps) {
    final up = shrink.clamp(0.0, maxExtent - minExtent);
    final low = safe + 70 + _title + 6, high = rowTop(safe);
    final top = math.max(high, low - up);
    // has made room for the menu button before it comes beside it
    final beside = ((high + _row + 44 - top) / 40).clamp(0.0, 1.0);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: Theme.of(context).scaffoldBackgroundColor,
        border: Border(
          bottom: BorderSide(
            color: context.frisk.line.withValues(alpha: top == high ? 1 : 0),
          ),
        ),
      ),
      child: Stack(
        children: [
          Positioned(
            top: safe + 70 - up,
            left: 16,
            right: 6,
            height: _title,
            child: Opacity(
              opacity: (1 - up / 24).clamp(0.0, 1.0),
              child: IgnorePointer(
                ignoring: up > 12,
                child: Row(
                  children: [
                    Expanded(
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        alignment: Alignment.centerLeft,
                        child: PageTitle(title),
                      ),
                    ),
                    Builder(
                      builder: (button) => IconButton(
                        icon: const Icon(Ic.more),
                        tooltip: moreLabel,
                        onPressed: () => openCmds(button, more),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          Positioned(
            top: top,
            left: lerpDouble(16, 68, beside),
            right: 16,
            height: _row,
            child: Row(
              spacing: 8,
              children: [
                Expanded(child: search),
                ?filter,
              ],
            ),
          ),
          Positioned(
            top: top + _row + 8,
            left: 16,
            right: 8,
            height: _tabs,
            child: Align(alignment: Alignment.centerLeft, child: tabs),
          ),
        ],
      ),
    );
  }

  @override
  bool shouldRebuild(_Bar old) => true;
}

/// Opens what was tapped, whatever it is.
void openFood(BuildContext context, FoodRow r) {
  switch (r.kind) {
    case 'recipe':
      openRecipe(context, r.id);
    case 'dish':
      openDish(context, r.id);
    case 'place':
      FoodQuery.instance.clear();
      placeWanted.value = r.id;
      Frame.instance.goFood(Food.out);
    default:
      openGrocery(context, r.id);
  }
}

/// Something to eat in a list: its picture or what it is, and its kcal at the end.
class FoodTile extends StatelessWidget {
  const FoodTile(this.r, {super.key});
  final FoodRow r;

  @override
  Widget build(BuildContext context) => Hit(
    leading: r.photo == null
        ? SizedBox.square(
            dimension: r.kind == 'recipe' ? 42 : 24,
            child: Icon(
              switch (r.kind) {
                'recipe' => Ic.utensils,
                'grocery' => Ic.leaf,
                _ => Ic.pin,
              },
              size: 19,
              color: context.colors.primary,
            ),
          )
        : ClipRRect(
            borderRadius: BorderRadius.circular(9),
            child: SizedBox.square(
              dimension: 42,
              child: Photo(r.photo, pixels: 126),
            ),
          ),
    title: r.title,
    detail: r.detail,
    value: r.kcal == null ? '' : context.l10n.kcalValue(n0(r.kcal!)),
    onTap: () => openFood(context, r),
  );
}

/// The name of a list of food, and what its kcal are for.
class FoodHead extends StatelessWidget {
  const FoodHead(this.title, {super.key, this.per, this.top = 14});
  final String title;
  final String? per;
  final double top;

  @override
  Widget build(BuildContext context) => Heading(
    title,
    top: top,
    trailing: per == null
        ? null
        : Padding(
            padding: const EdgeInsets.only(right: 6),
            child: Text('kcal $per', style: context.small),
          ),
  );
}

/// What a search found, each kind by itself.
class _Results extends StatelessWidget {
  const _Results(this.query);
  final FoodQuery query;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final f = query.found;
    if (f == null) return const SizedBox(height: 200);
    final only = query.only;
    final lists = [
      for (final (food, list, per) in [
        (Food.recipes, f.recipes, l.perPortionShort),
        (Food.groceries, f.groceries, l.per100gShort),
        (Food.out, f.out, l.perPortionShort),
      ])
        if ((only == null || only == food) && list.count > 0) (food, list, per),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (lists.isEmpty)
          Empty(icon: Ic.search, title: l.nothingFound(query.q)),
        for (final (food, list, per) in lists) ...[
          FoodHead(foodName(l, food), per: per),
          for (final r in only == null ? list.rows.take(5) : list.rows)
            FoodTile(r, key: ValueKey('${r.kind} ${r.id}')),
          if (only == null && list.count > 5)
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton(
                style: TextButton.styleFrom(padding: EdgeInsets.zero),
                onPressed: () => query.show(food),
                child: Text('${l.showAllN('${list.count}')} →'),
              ),
            )
          else if (list.count > list.rows.length)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 14),
              child: Text(
                l.shownOf('${list.rows.length}', '${list.count}'),
                style: context.small,
              ),
            ),
        ],
        const SizedBox(height: 10),
        if (only == null || only == Food.groceries)
          ShopSearchTile(
            q: query.q,
            onTap: () async {
              final id = await searchProducts(context, query.q);
              if (id != null && context.mounted) openGrocery(context, id);
            },
          ),
      ],
    );
  }
}
