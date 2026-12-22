import 'package:material_ui/material_ui.dart';

import '../collections/collections_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../tips/tips.dart';
import '../ui/widgets.dart';
import 'recipe_editor.dart';
import 'recipe_page.dart';

/// Recept: every recipe, searched and by category.
class RecipesPage extends StatefulWidget {
  const RecipesPage({super.key});

  @override
  State<RecipesPage> createState() => _RecipesPageState();
}

class _RecipesPageState extends State<RecipesPage> {
  final _q = TextEditingController();
  String? _tag;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  Future<(List<RecipeCard>, List<TagCount>)> _load() async =>
      (await core.recipes(q: _q.text, tag: _tag), await core.recipeTags());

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
        watch: (_q.text, _tag),
        load: _load,
        builder: (context, data) {
          final (cards, tags) = data;
          final searching = _q.text.trim().isNotEmpty || _tag != null;
          return CustomScrollView(
            slivers: [
              SliverToBoxAdapter(
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 8),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      SearchField(
                        controller: _q,
                        hint: l.recipeSearch,
                        onChanged: (_) => setState(() {}),
                      ),
                      if (tags.isNotEmpty) ...[
                        const SizedBox(height: 10),
                        SingleChildScrollView(
                          scrollDirection: Axis.horizontal,
                          child: Row(
                            spacing: 8,
                            children: [
                              for (final t in [
                                null,
                                ...tags.map((t) => t.tag),
                                // a category picked that no recipe has any more
                                if (_tag != null &&
                                    !tags.any((t) => t.tag == _tag))
                                  _tag,
                              ])
                                ChoiceChip(
                                  label: Text(t ?? l.all),
                                  selected: t == _tag,
                                  showCheckmark: false,
                                  onSelected: (_) => setState(() => _tag = t),
                                ),
                            ],
                          ),
                        ),
                      ],
                    ],
                  ),
                ),
              ),
              if (cards.isEmpty)
                SliverToBoxAdapter(
                  child: searching
                      ? Empty(
                          icon: Icons.search_off,
                          title: l.nothingFound(
                            _q.text.trim().isEmpty ? _tag! : _q.text.trim(),
                          ),
                        )
                      : Empty(
                          icon: Icons.menu_book_outlined,
                          title: l.noRecipes,
                          help: l.noRecipesHelp,
                        ),
                )
              else
                SliverPadding(
                  padding: const EdgeInsets.fromLTRB(16, 8, 16, 96),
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
                    itemCount: cards.length,
                    itemBuilder: (context, i) => _Card(cards[i]),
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
                if (c.kcal != null) l.kcalValue(n0(c.kcal!)),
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
