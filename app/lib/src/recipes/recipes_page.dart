import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../files/incoming.dart';
import '../food/food_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../tips/tips.dart';
import '../ui/widgets.dart';
import 'filters.dart';
import 'recipe_card.dart';
import 'recipe_editor.dart';
import 'recipe_page.dart';

/// Which recipes to show, asked for from somewhere else.
final recipesWanted = ValueNotifier<RecipeFilters?>(null);

void showRecipes(RecipeFilters f) {
  recipesWanted.value = f;
  FoodQuery.instance.clear();
  Frame.instance.goFood(Food.recipes);
}

Future<void> newRecipe(BuildContext context, {String title = ''}) async {
  final id = await openRecipeEditor(context, null, title: title);
  if (id != null && context.mounted) openRecipe(context, id);
}

/// Opens any recipe (of a category), or with `smart` one picked for what the week lacks.
/// From there "En annan" picks again.
Future<void> rollRecipe(
  BuildContext context, {
  String? tag,
  bool smart = false,
  bool again = false,
}) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  try {
    final tip = smart ? await core.suggestRecipe(today: today()) : null;
    final id = tip?.id ?? await core.randomRecipe(tag: tag);
    if (!context.mounted) return;
    if (id == null) return say(messenger, l.noRecipes);
    final why = tip == null ? '' : whyText(l, tip);
    if (again) Navigator.pop(context);
    openRecipe(
      Frame.instance.navigator.currentContext!,
      id,
      why: why.isEmpty ? l.randomOne : why,
      again: (page) => rollRecipe(page, tag: tag, smart: smart, again: true),
    );
  } catch (e) {
    say(messenger, problem(l, e));
  }
}

/// Recept: categories, a few rows, and all of them.
class RecipesPart extends StatefulWidget {
  const RecipesPart({super.key});

  @override
  State<RecipesPart> createState() => _RecipesPartState();
}

class _RecipesPartState extends State<RecipesPart> {
  final _scroll = ScrollController();
  final _filters = ValueNotifier(noFilters);

  /// Where the recipes begin, under the pictures.
  final _results = GlobalKey();

  @override
  void initState() {
    super.initState();
    _filters.addListener(() => setState(() {}));
    recipesWanted.addListener(_wanted);
    _wanted();
  }

  void _wanted() {
    final f = recipesWanted.value;
    if (f == null) return;
    recipesWanted.value = null;
    _set(f);
  }

  @override
  void dispose() {
    recipesWanted.removeListener(_wanted);
    _scroll.dispose();
    _filters.dispose();
    super.dispose();
  }

  RecipeFilters get f => _filters.value;
  void _set(RecipeFilters v) => _filters.value = v;

  /// A filter was picked, perhaps further down: up to what it shows, once that is on
  /// the page. Measured before, it would be where the results began among the rows
  /// that are about to go.
  bool _toResults = false;
  void _show() => setState(() => _toResults = true);

  void _scrollToResults(Duration _) {
    final at = _results.currentContext;
    if (!mounted || at == null || !_scroll.hasClients) return;
    final y = (at.findRenderObject()! as RenderBox)
        .localToGlobal(Offset.zero)
        .dy;
    final height = MediaQuery.sizeOf(context).height;
    final top = context.narrow ? FoodFrame.pinned(context) : 20;
    if (y < top || y > height * 0.75) {
      _scroll.animateTo(
        math.max(0, _scroll.offset + y - top),
        duration: const Duration(milliseconds: 250),
        curve: Curves.easeOut,
      );
    }
  }

  bool _isOn(String kind, String tag) => switch (kind) {
    'tag' => f.tags.contains(tag),
    'quick' => f.minutes == 30,
    _ => f.collection == kind,
  };

  void _apply(String kind, String tag, {bool flip = true}) {
    final off = flip && _isOn(kind, tag);
    _set(switch (kind) {
      'tag' => off || !f.tags.contains(tag) ? f.flipTag(tag) : f,
      'quick' => f.but(minutes: () => off ? null : 30),
      _ => f.but(collection: () => off ? null : kind),
    });
    if (!off) _show();
  }

  void _clear() {
    _toResults = false;
    _set(f.cleared());
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader(
      watch: f,
      load: () async {
        final asked = f;
        return (asked, await core.browse(filters: asked));
      },
      builder: (context, answer) {
        final (asked, b) = answer;
        if (_toResults && asked == f) {
          _toResults = false;
          WidgetsBinding.instance.addPostFrameCallback(_scrollToResults);
        }
        final picked = [
          for (final t in f.tags) (t, f.flipTag(t)),
          for (final i in b.ingredients) (i.name, f.flipIngredient(i.id)),
          if (f.minutes != null)
            (l.maxMinutes('${f.minutes}'), f.but(minutes: () => null)),
          if (f.collection != null)
            (
              b.collection ?? specialName(l, f.collection!),
              f.but(collection: () => null),
            ),
        ];
        return FoodFrame(
          Food.recipes,
          maxWidth: 1240,
          controller: _scroll,
          bleed: true,
          tag: f.tags.firstOrNull,
          onFilter: () => openFilters(context, _filters),
          picked: [
            for (final (name, without) in picked) (name, () => _set(without)),
          ],
          action: PageAction(
            l.add,
            null,
            menu: [
              Cmd(Ic.edit, l.newRecipe, () => newRecipe(context)),
              Cmd(Ic.upload, l.openSentRecipe, () => openRecipeFile(context)),
            ],
          ),
          slivers: [
            if (_bubbles.isNotEmpty || b.home != null)
              SliverToBoxAdapter(child: _pictures(l, b.home)),
            if (b.home != null)
              for (final (i, s) in b.home!.shelves.indexed)
                SliverToBoxAdapter(
                  child: _Row(
                    s,
                    band: i == 1,
                    onAll: () => _apply(s.kind, '', flip: false),
                  ),
                ),
            SliverToBoxAdapter(
              child: _Edges(
                child: Column(
                  key: _results,
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    const SizedBox(height: 18),
                    const Divider(),
                    const SizedBox(height: 20),
                    _ResultsHead(
                      title: picked.length == 1
                          ? picked.first.$1
                          : b.home == null
                          ? l.matching
                          : l.allRecipes,
                      count: b.cards.length,
                      sort: f.sort,
                      onSort: (s) => _set(f.but(sort: s)),
                      onClear: b.home == null ? _clear : null,
                    ),
                    const SizedBox(height: 16),
                  ],
                ),
              ),
            ),
            if (b.cards.isEmpty)
              SliverToBoxAdapter(
                child: b.home == null
                    ? Empty(icon: Ic.search, title: l.noMatches)
                    : Empty(
                        icon: Ic.utensils,
                        title: l.noRecipes,
                        help: l.noRecipesHelp,
                      ),
              )
            else
              _Grid(b.cards),
          ],
        );
      },
    );
  }

  /// Kept while filtering, when the core sends none.
  List<Bubble> _bubbles = const [];

  Widget _pictures(L10n l, Home? home) {
    if (home != null) _bubbles = home.bubbles;
    return Builder(
      builder: (context) => SizedBox(
        height: 108 + MediaQuery.textScalerOf(context).scale(48),
        child: ListView.separated(
          scrollDirection: Axis.horizontal,
          padding: EdgeInsets.symmetric(
            horizontal: PageSide.of(context).side - 6,
          ),
          itemCount: _bubbles.length,
          separatorBuilder: (_, _) => const SizedBox(width: 18),
          itemBuilder: (context, i) {
            final x = _bubbles[i];
            final on = _isOn(x.kind, x.tag);
            return Semantics(
              button: true,
              selected: on,
              child: InkWell(
                borderRadius: radius,
                onTap: () => _apply(x.kind, x.tag),
                child: SizedBox(
                  width: 104,
                  child: Column(
                    children: [
                      Container(
                        width: 88,
                        height: 88,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          border: Border.all(
                            width: 3,
                            color: on
                                ? context.colors.primary
                                : Colors.transparent,
                          ),
                        ),
                        child: ClipOval(child: Photo(x.photo, pixels: 300)),
                      ),
                      const SizedBox(height: 4),
                      Text(
                        x.tag,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.titleSmall,
                      ),
                      const SizedBox(height: 4),
                      Text(
                        l.nRecipes(x.count).toUpperCase(),
                        semanticsLabel: l.nRecipes(x.count),
                        style: context.text.labelSmall!.copyWith(
                          fontSize: 11,
                          fontWeight: FontWeight.w600,
                          color: context.frisk.muted,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            );
          },
        ),
      ),
    );
  }
}

/// Between the page's edges, on a page whose slivers take the whole width.
class _Edges extends StatelessWidget {
  const _Edges({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.symmetric(horizontal: PageSide.of(context).side),
    child: child,
  );
}

/// A row of recipes to pull sideways, one of them on a green band.
class _Row extends StatefulWidget {
  const _Row(this.s, {required this.band, required this.onAll});
  final Shelf s;
  final bool band;
  final VoidCallback onAll;

  @override
  State<_Row> createState() => _RowState();
}

class _RowState extends State<_Row> {
  final _scroll = ScrollController();

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  void _move(int way) => _scroll.animateTo(
    (_scroll.offset + way * _scroll.position.viewportDimension * 0.85).clamp(
      0,
      _scroll.position.maxScrollExtent,
    ),
    duration: const Duration(milliseconds: 300),
    curve: Curves.easeOut,
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final page = PageSide.of(context);
    final narrow = context.narrow;
    final ink = widget.band ? context.frisk.bandInk : null;
    final (title, help) = switch (widget.s.kind) {
      'quick' => (l.colQuick, l.colQuickHelp),
      'new' => (l.colNew, l.colNewHelp),
      'top' => (l.colTop, l.colTopHelp),
      _ => (l.colSaved, l.colSavedHelp),
    };
    final width = narrow
        ? ((page.width - page.side * 2) * 0.72).clamp(200.0, 320.0)
        : 248.0;
    Widget arrow(IconData icon, String label, int way) => IconButton.outlined(
      icon: Icon(icon, size: 16),
      tooltip: label,
      onPressed: () => _move(way),
      constraints: const BoxConstraints.tightFor(width: 36, height: 36),
      padding: EdgeInsets.zero,
      style: IconButton.styleFrom(
        minimumSize: const Size.square(34),
        foregroundColor: ink ?? context.colors.onSurface,
        backgroundColor: widget.band ? null : context.frisk.surface,
        side: BorderSide(
          width: 1.5,
          color: ink?.withValues(alpha: 0.35) ?? context.frisk.line,
        ),
      ),
    );
    return Container(
      color: widget.band ? context.frisk.band : null,
      margin: EdgeInsets.only(top: widget.band ? 10 : 0),
      padding: EdgeInsets.symmetric(vertical: widget.band ? 34 : 22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _Edges(
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Semantics(
                        header: true,
                        child: Text(
                          title,
                          style: context.text.titleLarge!.copyWith(
                            color: ink,
                            fontSize: narrow ? 22 : 28,
                          ),
                        ),
                      ),
                      const SizedBox(height: 2),
                      Text(
                        help,
                        style: context.muted.copyWith(
                          color: ink?.withValues(alpha: 0.72),
                        ),
                      ),
                    ],
                  ),
                ),
                if (!narrow) ...[
                  arrow(Ic.chevronLeft, l.earlier, -1),
                  const SizedBox(width: 8),
                  arrow(Ic.chevronRight, l.later, 1),
                ],
                TextButton(
                  onPressed: widget.onAll,
                  style: TextButton.styleFrom(
                    foregroundColor: ink,
                    padding: const EdgeInsets.only(left: 10),
                    minimumSize: const Size(0, 32),
                  ),
                  child: Text('${l.seeAll} →', semanticsLabel: l.seeAll),
                ),
              ],
            ),
          ),
          const SizedBox(height: 14),
          SingleChildScrollView(
            controller: _scroll,
            scrollDirection: Axis.horizontal,
            padding: EdgeInsets.symmetric(horizontal: page.side),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 18,
              children: [
                for (final c in widget.s.cards)
                  SizedBox(
                    width: width,
                    child: RecipeTile(c, ink: ink),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _ResultsHead extends StatelessWidget {
  const _ResultsHead({
    required this.title,
    required this.count,
    required this.sort,
    required this.onSort,
    required this.onClear,
  });
  final String title, sort;
  final int count;
  final ValueChanged<String> onSort;
  final VoidCallback? onClear;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final by = core.sortChoices();
    return Wrap(
      alignment: WrapAlignment.spaceBetween,
      crossAxisAlignment: WrapCrossAlignment.end,
      spacing: 12,
      runSpacing: 8,
      children: [
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Semantics(
              header: true,
              child: Text(
                title,
                style: context.text.titleLarge!.copyWith(
                  fontSize: context.narrow ? 22 : 28,
                ),
              ),
            ),
            Wrap(
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                Text(l.nRecipes(count), style: context.muted),
                if (onClear != null)
                  TextButton(onPressed: onClear, child: Text(l.clearFilters)),
              ],
            ),
          ],
        ),
        Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 8,
          children: [
            Text(l.sortBy, style: context.small),
            Select<String>(
              pill: true,
              value: sort.isEmpty ? 'az' : sort,
              options: [
                for (final s in const ['az', 'rating', 'new', 'quick'])
                  (s, sortLabel(l, s, null)),
                for (final s in by.most) ('most:${s.key}', l.sortMost(s.name)),
                for (final s in by.least)
                  ('least:${s.key}', l.sortLeast(s.name)),
              ],
              onChanged: onSort,
            ),
          ],
        ),
      ],
    );
  }
}

/// The recipes, each row as high as it needs to be.
class _Grid extends StatelessWidget {
  const _Grid(this.cards);
  final List<RecipeCard> cards;

  @override
  Widget build(BuildContext context) {
    final page = PageSide.of(context);
    final narrow = context.narrow;
    final gap = narrow ? 12.0 : 20.0;
    final inner = page.width - page.side * 2;
    final n = narrow && inner < 600
        ? 2
        : math.max(2, ((inner + gap) / (230 + gap)).floor());
    return SliverPadding(
      padding: EdgeInsets.symmetric(horizontal: page.side),
      sliver: SliverList.separated(
        itemCount: (cards.length / n).ceil(),
        separatorBuilder: (_, _) => SizedBox(height: narrow ? 20 : 28),
        itemBuilder: (context, row) => Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: gap,
          children: [
            for (var i = row * n; i < (row + 1) * n; i++)
              Expanded(
                child: i < cards.length
                    ? RecipeTile(cards[i])
                    : const SizedBox.shrink(),
              ),
          ],
        ),
      ),
    );
  }
}
