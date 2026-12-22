import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

const noFilters = RecipeFilters(q: '', tags: [], ingredients: [], sort: 'az');

/// The core's word for "in any of my collections".
const savedOnes = 'fav';

extension Filtering on RecipeFilters {
  /// `minutes` and `collection` are functions, so they can be set to nothing.
  RecipeFilters but({
    String? q,
    List<String>? tags,
    List<String>? ingredients,
    int? Function()? minutes,
    String? Function()? collection,
    String? sort,
  }) => RecipeFilters(
    q: q ?? this.q,
    tags: tags ?? this.tags,
    ingredients: ingredients ?? this.ingredients,
    minutes: minutes == null ? this.minutes : minutes(),
    collection: collection == null ? this.collection : collection(),
    sort: sort ?? this.sort,
  );

  RecipeFilters flipTag(String t) => but(tags: _flip(tags, t));
  RecipeFilters flipIngredient(String id) =>
      but(ingredients: _flip(ingredients, id));

  /// None picked; the words and the order stay.
  RecipeFilters cleared() => noFilters.but(q: q, sort: sort);

  /// How many are picked, the words not counted.
  int get picked =>
      tags.length +
      ingredients.length +
      (minutes == null ? 0 : 1) +
      (collection == null ? 0 : 1);
}

List<String> _flip(List<String> v, String x) =>
    v.contains(x) ? [...v.where((y) => y != x)] : [...v, x];

String sortLabel(L10n l, String sort, String? nutrient) => switch (sort) {
  'rating' => l.sortRating,
  'new' => l.sortNew,
  'quick' => l.sortQuick,
  final s when s.startsWith('most:') => l.sortMost(nutrient ?? ''),
  final s when s.startsWith('least:') => l.sortLeast(nutrient ?? ''),
  _ => l.sortAz,
};

/// "Sortera": the plain orders, and most or least of something per serving.
Future<String?> pickSort(BuildContext context, String now) =>
    showAppSheet<String>(context, (context) {
      final l = context.l10n;
      final by = core.sortChoices();
      Widget chip(String key, String name) => ChoiceChip(
        label: Text(name),
        selected: key == now,
        showCheckmark: false,
        onSelected: (_) => Navigator.pop(context, key),
      );
      Widget chips(List<Widget> c) => Chips(children: c);
      return SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(l.sortBy, style: context.text.titleLarge),
            const SizedBox(height: 12),
            chips([
              for (final s in const ['az', 'rating', 'new', 'quick'])
                chip(s, sortLabel(l, s, null)),
            ]),
            Heading(l.mostPerServing),
            chips([for (final s in by.most) chip('most:${s.key}', s.name)]),
            Heading(l.leastPerServing),
            chips([for (final s in by.least) chip('least:${s.key}', s.name)]),
          ],
        ),
      );
    });

/// "Filtrera": every filter, each choice with how many recipes it would show. What is
/// picked applies at once.
Future<void> openFilters(
  BuildContext context,
  ValueNotifier<RecipeFilters> filters,
) => showAppSheet<void>(context, (_) => _FilterSheet(filters));

class _FilterSheet extends StatefulWidget {
  const _FilterSheet(this.filters);
  final ValueNotifier<RecipeFilters> filters;

  @override
  State<_FilterSheet> createState() => _FilterSheetState();
}

class _FilterSheetState extends State<_FilterSheet> {
  final _q = TextEditingController();

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  RecipeFilters get f => widget.filters.value;
  void _set(RecipeFilters v) => setState(() => widget.filters.value = v);

  /// One that would leave nothing can't be picked, only taken away.
  Widget _chip(String name, int count, bool on, RecipeFilters Function() to) =>
      FilterChip(
        label: Text.rich(
          TextSpan(
            text: name,
            children: [TextSpan(text: '  $count', style: context.small)],
          ),
        ),
        selected: on,
        showCheckmark: false,
        onSelected: count == 0 && !on ? null : (_) => _set(to()),
      );

  Widget _ingredient(IngredientChoice c) {
    final on = f.ingredients.contains(c.id);
    return CheckboxListTile(
      dense: true,
      visualDensity: VisualDensity.compact,
      contentPadding: EdgeInsets.only(left: 20.0 * c.depth),
      controlAffinity: ListTileControlAffinity.leading,
      title: Text(c.name, style: context.text.bodyLarge),
      secondary: Text('${c.count}', style: context.small),
      value: on,
      onChanged: c.count == 0 && !on
          ? null
          : (_) => _set(f.flipIngredient(c.id)),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    return SizedBox(
      // the same height whatever is in it, so nothing jumps while picking
      height: (MediaQuery.sizeOf(context).height - keyboard) * 0.85,
      child: Loader(
        watch: (f, _q.text),
        load: () => core.filterChoices(filters: f, q: _q.text, today: today()),
        builder: (context, c) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(l.filter, style: context.text.titleLarge),
            const SizedBox(height: 8),
            Expanded(
              child: ListView(
                children: [
                  if (c.tags.isNotEmpty) ...[
                    Heading(l.categoryTitle),
                    Chips(
                      children: [
                        for (final t in c.tags)
                          _chip(
                            t.name,
                            t.count,
                            f.tags.contains(t.id),
                            () => f.flipTag(t.id),
                          ),
                      ],
                    ),
                  ],
                  Heading(l.timeTitle),
                  Chips(
                    children: [
                      for (final m in c.minutes)
                        _chip(
                          l.maxMinutes('${m.minutes}'),
                          m.count,
                          f.minutes == m.minutes,
                          () => f.but(
                            minutes: () =>
                                f.minutes == m.minutes ? null : m.minutes,
                          ),
                        ),
                    ],
                  ),
                  if (c.collections.isNotEmpty) ...[
                    Heading(l.collectionTitle),
                    Chips(
                      children: [
                        for (final (id, name, count) in [
                          (savedOnes, l.savedRecipes, c.saved),
                          for (final x in c.collections)
                            (x.id, x.name, x.count),
                        ])
                          _chip(
                            name,
                            count,
                            f.collection == id,
                            () => f.but(
                              collection: () => f.collection == id ? null : id,
                            ),
                          ),
                      ],
                    ),
                  ],
                  Heading(l.ingredients),
                  SearchField(
                    controller: _q,
                    hint: l.filterIngredients,
                    onChanged: (_) => setState(() {}),
                  ),
                  if (c.ingredients.isEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 16),
                      child: Text(l.noIngredientFound, style: context.small),
                    ),
                  for (final s in c.ingredients)
                    if (s.name.isEmpty)
                      ...s.choices.map(_ingredient)
                    else
                      Fold(
                        key: ValueKey(s.name),
                        title: s.name,
                        trailing: switch (s.choices
                            .where((x) => f.ingredients.contains(x.id))
                            .length) {
                          0 => null,
                          final n => '$n',
                        },
                        child: Column(
                          children: [...s.choices.map(_ingredient)],
                        ),
                      ),
                ],
              ),
            ),
            const SizedBox(height: 12),
            Row(
              spacing: 12,
              children: [
                Expanded(
                  child: OutlinedButton(
                    onPressed: f.picked == 0 ? null : () => _set(f.cleared()),
                    child: Text(l.clearFilters),
                  ),
                ),
                Expanded(
                  child: FilledButton(
                    onPressed: () => Navigator.pop(context),
                    child: Text(l.showRecipes(c.shown)),
                  ),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}
