import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../collections/collections_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../tips/tips.dart';
import '../ui/hints.dart';
import '../ui/widgets.dart';
import 'filters.dart';
import 'recipe_card.dart';
import 'recipe_editor.dart';
import 'recipe_page.dart';

/// Recept: all of them, and those saved.
class RecipesPage extends StatelessWidget {
  const RecipesPage({super.key});

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: Frame.instance.tabs[Part.recipes]!,
    builder: (context, at, _) =>
        Kept(at: at, children: const [_AllRecipes(), CollectionsPage()]),
  );
}

Widget recipeTabs(L10n l) => PageTabs(Part.recipes, [
  (Ic.home, l.allRecipes),
  (Ic.bookmark, l.savedRecipes),
]);

/// A category to show, asked for from somewhere else.
final tagWanted = ValueNotifier<String?>(null);

Future<void> newRecipe(BuildContext context, {String title = ''}) async {
  final id = await openRecipeEditor(context, null, title: title);
  if (id != null && context.mounted) openRecipe(context, id);
}

/// "Slumpa": any recipe, or one picked for what the week lacks, whichever was chosen last
/// (press and hold to choose).
class Roll {
  Roll._();
  static final smart = ValueNotifier(false);
  static bool _read = false;

  static Future<void> read() async {
    if (_read) return;
    _read = true;
    smart.value = await core.choice(key: 'random') == 'smart';
  }

  static PageTool tool(BuildContext context, {String? tag, bool main = false}) {
    final l = context.l10n;
    final picked = smart.value;
    return PageTool(
      picked ? Ic.sparkle : Ic.dice,
      picked
          ? l.suggest
          : tag == null
          ? l.random
          : l.randomIn(tag),
      () => go(context, tag: tag),
      onHold: () => choose(context, tag: tag),
      inMenu: true,
      main: main,
      quiet: !main,
    );
  }

  static Future<void> go(BuildContext context, {String? tag}) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    try {
      if (smart.value) {
        final r = await core.suggestRecipe(today: today());
        if (!context.mounted) return;
        if (r != null) {
          final why = whyText(l, r);
          openRecipe(context, r.id, why: why.isEmpty ? null : why);
          return;
        }
      }
      final id = await core.randomRecipe(tag: tag);
      if (!context.mounted) return;
      id == null ? say(messenger, l.noRecipes) : openRecipe(context, id);
    } catch (e) {
      say(messenger, problem(l, e));
    }
  }

  static Future<void> choose(BuildContext context, {String? tag}) async {
    final l = context.l10n;
    final v = await showAppSheet<bool>(
      context,
      (context) => Column(
        children: [
          for (final (s, icon, name, help) in [
            (false, Ic.dice, l.random, l.randomHelp),
            (true, Ic.sparkle, l.suggest, l.suggestHelp),
          ])
            ListTile(
              leading: Icon(icon),
              title: Text(name),
              subtitle: Text(help),
              selected: s == smart.value,
              selectedTileColor: context.colors.primaryContainer,
              shape: const RoundedRectangleBorder(borderRadius: radius),
              onTap: () => Navigator.pop(context, s),
            ),
        ],
      ),
      title: l.randomTitle,
      width: 380,
    );
    if (v == null) return;
    smart.value = v;
    await core.setChoice(key: 'random', value: v ? 'smart' : null);
    if (context.mounted) go(context, tag: tag);
  }
}

class _AllRecipes extends StatefulWidget {
  const _AllRecipes();

  @override
  State<_AllRecipes> createState() => _AllRecipesState();
}

class _AllRecipesState extends State<_AllRecipes> {
  final _q = TextEditingController();
  final _focus = FocusNode();
  final _scroll = ScrollController();
  final _filters = ValueNotifier(noFilters);

  /// Where the recipes begin, under the pictures.
  final _results = GlobalKey();

  @override
  void initState() {
    super.initState();
    _filters.addListener(() => setState(() {}));
    Roll.smart.addListener(_changed);
    tagWanted.addListener(_wanted);
    Roll.read();
    _wanted();
  }

  void _changed() => setState(() {});

  void _wanted() {
    final tag = tagWanted.value;
    if (tag == null) return;
    tagWanted.value = null;
    _q.clear();
    _set(noFilters.but(tags: [tag]));
  }

  @override
  void dispose() {
    Roll.smart.removeListener(_changed);
    tagWanted.removeListener(_wanted);
    _q.dispose();
    _focus.dispose();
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
    if (y < 0 || y > height * 0.75) {
      _scroll.animateTo(
        math.max(0, _scroll.offset + y - (context.narrow ? 80 : 20)),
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

  void _take(SearchHint h) {
    if (h.kind == 'recipe') {
      openRecipe(context, h.id);
      return;
    }
    // a category or an ingredient takes the place of the words typed
    _q.clear();
    _focus.unfocus();
    final g = f.but(q: '');
    _set(h.kind == 'tag' ? g.flipTag(h.id) : g.flipIngredient(h.id));
    _show();
  }

  void _clear() {
    _q.clear();
    _toResults = false;
    _set(f.cleared().but(q: ''));
  }

  List<Hint> _hints(L10n l, Browse b) => f.q.trim().isEmpty
      ? const []
      : [
          Hint(l.searchFor(f.q.trim()), () {
            _focus.unfocus();
            _show();
          }, icon: Ic.search),
          for (final h in b.hints)
            Hint(
              h.name,
              () => _take(h),
              detail: h.path,
              badge: switch (h.kind) {
                'tag' => l.isCategory,
                'grocery' => l.isIngredient,
                _ => l.isRecipe,
              },
            ),
        ];

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final narrow = context.narrow;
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
        final roll = Roll.tool(context, tag: f.tags.firstOrNull, main: true);
        final filter = PageTool(
          Ic.filter,
          l.filter,
          () => openFilters(context, _filters),
          count: f.picked,
        );
        final search = HintBox(
          hints: _hints(l, b),
          child: _SearchPill(
            controller: _q,
            focus: _focus,
            picked: [
              for (final (name, without) in picked)
                InputChip(
                  label: Text(name),
                  selected: true,
                  showCheckmark: false,
                  onPressed: () => _set(without),
                  onDeleted: () => _set(without),
                ),
            ],
            onChanged: (q) => _set(f.but(q: q)),
            onSubmitted: (_) => _show(),
            onClear: () {
              _q.clear();
              _set(f.but(q: ''));
            },
          ),
        );
        return AppPage(
          part: Part.recipes,
          tabs: recipeTabs(l),
          title: l.homeTitle,
          maxWidth: 1240,
          controller: _scroll,
          tools: [roll, filter],
          wide: [
            OutlinedButton.icon(
              onPressed: () => newRecipe(context),
              icon: const Icon(Ic.plus),
              label: Text(l.newRecipe),
            ),
          ],
          action: PageAction(l.newRecipe, () => newRecipe(context)),
          search: _focus,
          bleed: true,
          head: [
            if (narrow)
              search
            else
              Row(
                spacing: 10,
                children: [
                  Flexible(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 620),
                      child: search,
                    ),
                  ),
                  OutlinedButton.icon(
                    onPressed: filter.onTap,
                    icon: const Icon(Ic.filter),
                    label: Row(
                      spacing: 6,
                      children: [
                        Text(l.filter),
                        if (f.picked > 0) CountDot(f.picked),
                      ],
                    ),
                  ),
                  FilledButton.icon(
                    onPressed: roll.onTap,
                    onLongPress: roll.onHold,
                    icon: Icon(roll.icon),
                    label: Text(roll.label),
                  ),
                ],
              ),
            const SizedBox(height: 14),
          ],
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
                      title: picked.length == 1 && f.q.trim().isEmpty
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
            final name = switch (x.kind) {
              'quick' => l.colQuick,
              'new' => l.colNew,
              'fav' => l.colSaved,
              _ => x.tag,
            };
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
                        name,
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

/// The words typed, and the filters picked before them.
class _SearchPill extends StatelessWidget {
  const _SearchPill({
    required this.controller,
    required this.focus,
    required this.picked,
    required this.onChanged,
    required this.onSubmitted,
    required this.onClear,
  });
  final TextEditingController controller;
  final FocusNode focus;
  final List<Widget> picked;
  final ValueChanged<String> onChanged, onSubmitted;
  final VoidCallback onClear;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return ListenableBuilder(
      listenable: Listenable.merge([focus, controller]),
      builder: (context, _) => Container(
        padding: const EdgeInsets.only(left: 16, right: 4),
        decoration: BoxDecoration(
          color: context.frisk.surface,
          borderRadius: BorderRadius.circular(26),
          border: Border.all(
            width: 1.5,
            color: focus.hasFocus ? context.colors.primary : context.frisk.line,
          ),
        ),
        child: Row(
          children: [
            Icon(Ic.search, color: context.frisk.muted),
            const SizedBox(width: 10),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (picked.isNotEmpty)
                    Padding(
                      padding: const EdgeInsets.only(top: 8),
                      child: Wrap(spacing: 6, runSpacing: 6, children: picked),
                    ),
                  TextField(
                    controller: controller,
                    focusNode: focus,
                    onChanged: onChanged,
                    onSubmitted: onSubmitted,
                    textInputAction: TextInputAction.search,
                    decoration: InputDecoration(
                      hintText: picked.isEmpty ? l.recipeSearch : l.searchMore,
                      filled: false,
                      border: InputBorder.none,
                      enabledBorder: InputBorder.none,
                      focusedBorder: InputBorder.none,
                      contentPadding: const EdgeInsets.symmetric(vertical: 13),
                    ),
                  ),
                ],
              ),
            ),
            if (controller.text.isNotEmpty)
              IconButton(
                icon: const Icon(Ic.close),
                tooltip: l.clearSearch,
                onPressed: onClear,
              ),
          ],
        ),
      ),
    );
  }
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
