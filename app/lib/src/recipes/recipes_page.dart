import 'package:material_ui/material_ui.dart';

import '../collections/collections_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../tips/tips.dart';
import '../ui/widgets.dart';
import 'filters.dart';
import 'recipe_editor.dart';
import 'recipe_page.dart';

/// Recept: every recipe, searched, filtered and sorted.
class RecipesPage extends StatefulWidget {
  const RecipesPage({super.key});

  @override
  State<RecipesPage> createState() => _RecipesPageState();
}

class _RecipesPageState extends State<RecipesPage> {
  final _q = TextEditingController();
  final _filters = ValueNotifier(noFilters);

  @override
  void initState() {
    super.initState();
    _filters.addListener(() => setState(() {}));
  }

  @override
  void dispose() {
    _q.dispose();
    _filters.dispose();
    super.dispose();
  }

  RecipeFilters get f => _filters.value;
  void _set(RecipeFilters v) => _filters.value = v;

  Future<void> _sort() async {
    final s = await pickSort(context, f.sort);
    if (s != null && mounted) _set(f.but(sort: s));
  }

  /// The ingredient itself instead of the word typed.
  void _take(FilterChoice c) {
    _q.clear();
    _set(f.but(q: '').flipIngredient(c.id));
  }

  void _clear() {
    _q.clear();
    _set(f.cleared().but(q: ''));
  }

  Future<void> _suggest() async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    try {
      final r = await core.suggestRecipe(today: today());
      if (!mounted) return;
      if (r == null) return say(messenger, l.nothingToSuggest);
      final why = whyText(l, r);
      openRecipe(context, r.id, why: why.isEmpty ? null : why);
    } catch (e) {
      say(messenger, problem(l, e));
    }
  }

  Future<void> _new() async {
    final id = await openRecipeEditor(context, null);
    if (id != null && mounted) openRecipe(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(
        title: Text(l.navRecipes),
        actions: [
          IconButton(
            icon: const Icon(Icons.auto_awesome_outlined),
            color: context.colors.primary,
            tooltip: l.suggestOne,
            onPressed: _suggest,
          ),
          TextButton.icon(
            onPressed: () => openCollections(context),
            icon: const Icon(Icons.bookmarks_outlined),
            label: Text(l.collections),
          ),
          const SizedBox(width: 8),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        heroTag: null,
        onPressed: _new,
        icon: const Icon(Icons.add),
        label: Text(l.newRecipe),
      ),
      body: Loader(
        watch: f,
        load: () => core.browse(filters: f),
        builder: (context, b) {
          final filtered = f.picked > 0 || f.q.trim().isNotEmpty;
          // what is picked besides the categories, which show it themselves
          final picked = [
            for (final i in b.ingredients) (i.name, f.flipIngredient(i.id)),
            if (f.minutes != null)
              (l.maxMinutes('${f.minutes}'), f.but(minutes: () => null)),
            if (f.collection != null)
              (b.collection ?? l.savedRecipes, f.but(collection: () => null)),
          ];
          return CustomScrollView(
            slivers: [
              SliverToBoxAdapter(
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 0),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Row(
                        spacing: 8,
                        children: [
                          Expanded(
                            child: SearchField(
                              controller: _q,
                              hint: l.recipeSearch,
                              onChanged: (q) => _set(f.but(q: q)),
                            ),
                          ),
                          IconButton(
                            icon: Badge.count(
                              count: f.picked,
                              isLabelVisible: f.picked > 0,
                              backgroundColor: context.colors.primary,
                              textColor: context.colors.onPrimary,
                              child: const Icon(Icons.tune),
                            ),
                            tooltip: l.filter,
                            onPressed: () => openFilters(context, _filters),
                          ),
                        ],
                      ),
                      if (b.hints.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(top: 8),
                          child: Chips(
                            children: [
                              for (final h in b.hints)
                                ActionChip(
                                  avatar: const Icon(Icons.add),
                                  label: Text('${h.name}  ${h.count}'),
                                  onPressed: () => _take(h),
                                ),
                            ],
                          ),
                        ),
                      if (b.tags.isNotEmpty) ...[
                        const SizedBox(height: 10),
                        SingleChildScrollView(
                          scrollDirection: Axis.horizontal,
                          child: Row(
                            spacing: 8,
                            children: [
                              for (final t in b.tags)
                                FilterChip(
                                  label: Text(t.tag),
                                  selected: f.tags.contains(t.tag),
                                  showCheckmark: false,
                                  onSelected: (_) => _set(f.flipTag(t.tag)),
                                ),
                            ],
                          ),
                        ),
                      ],
                      if (picked.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(top: 8),
                          child: Chips(
                            children: [
                              for (final (name, without) in picked)
                                InputChip(
                                  label: Text(name),
                                  selected: true,
                                  showCheckmark: false,
                                  onPressed: () => _set(without),
                                  onDeleted: () => _set(without),
                                ),
                            ],
                          ),
                        ),
                      if (filtered || b.cards.isNotEmpty)
                        Row(
                          children: [
                            Text(
                              l.nRecipes(b.cards.length),
                              style: context.small,
                            ),
                            if (filtered)
                              TextButton(
                                onPressed: _clear,
                                child: Text(l.clearDone),
                              ),
                            const Spacer(),
                            TextButton.icon(
                              onPressed: _sort,
                              icon: const Icon(Icons.swap_vert),
                              label: Text(sortLabel(l, f.sort, b.sortName)),
                            ),
                          ],
                        ),
                    ],
                  ),
                ),
              ),
              if (b.cards.isEmpty)
                SliverToBoxAdapter(
                  child: filtered
                      ? Empty(
                          icon: Icons.search_off,
                          title: f.picked > 0
                              ? l.noMatches
                              : l.nothingFound(f.q.trim()),
                        )
                      : Empty(
                          icon: Icons.menu_book_outlined,
                          title: l.noRecipes,
                          help: l.noRecipesHelp,
                        ),
                )
              else
                SliverPadding(
                  padding: const EdgeInsets.fromLTRB(16, 4, 16, 96),
                  sliver: SliverGrid.builder(
                    gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
                      maxCrossAxisExtent: 260,
                      mainAxisSpacing: 16,
                      crossAxisSpacing: 14,
                      // the photo, and two lines of title with their details,
                      // taller when the person's text is
                      mainAxisExtent:
                          140 + MediaQuery.textScalerOf(context).scale(74),
                    ),
                    itemCount: b.cards.length,
                    itemBuilder: (context, i) => _Card(b.cards[i]),
                  ),
                ),
            ],
          );
        },
      ),
    );
  }
}

class _Card extends StatelessWidget {
  const _Card(this.c);
  final RecipeCard c;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Semantics(
      button: true,
      child: InkWell(
        borderRadius: BorderRadius.circular(14),
        onTap: () => openRecipe(context, c.id),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              height: 130,
              width: double.infinity,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(14),
                child: Photo(c.photo),
              ),
            ),
            const SizedBox(height: 8),
            Text(
              c.title,
              maxLines: 2,
              overflow: TextOverflow.ellipsis,
              style: context.text.titleSmall!.copyWith(
                fontWeight: FontWeight.w700,
                height: 1.2,
              ),
            ),
            const SizedBox(height: 2),
            Text(
              [
                if (c.minutes != null) l.minutes('${c.minutes}'),
                // what they are sorted by, in place of kcal
                if (c.value != null)
                  c.value!
                else if (c.kcal != null)
                  l.kcalValue(n0(c.kcal!)),
                if (c.stars != null) '★ ${c.stars}',
              ].join(' · '),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.small,
            ),
          ],
        ),
      ),
    );
  }
}
