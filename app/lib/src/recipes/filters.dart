import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

const noFilters = RecipeFilters(q: '', tags: [], ingredients: [], sort: 'az');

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

/// What the core's own collections are called: "new", "top" and "fav".
String specialName(L10n l, String id) => switch (id) {
  'new' => l.colNew,
  'top' => l.colTop,
  _ => l.colSaved,
};

/// "Filtrera": the categories and times as they are, the ingredients folded in; each choice
/// with how many recipes it would show. What is picked applies at once.
Future<void> openFilters(
  BuildContext context,
  ValueNotifier<RecipeFilters> filters,
) {
  final shown = ValueNotifier(0);
  return showBeside<void>(
    context,
    title: context.l10n.filter,
    builder: (_) => _Filters(filters, shown),
    actions: (context) => ListenableBuilder(
      listenable: Listenable.merge([filters, shown]),
      builder: (context, _) => BesideActions(
        clear: filters.value.picked == 0
            ? null
            : () => filters.value = filters.value.cleared(),
        show: context.l10n.showRecipes(shown.value),
      ),
    ),
  );
}

class _Filters extends StatefulWidget {
  const _Filters(this.filters, this.shown);
  final ValueNotifier<RecipeFilters> filters;
  final ValueNotifier<int> shown;

  @override
  State<_Filters> createState() => _FiltersState();
}

class _FiltersState extends State<_Filters> {
  final _q = TextEditingController();

  /// Ingredients folded out to what is under them.
  final _open = <String>{};
  late final _first = widget.filters.value;

  @override
  void initState() {
    super.initState();
    _first;
    widget.filters.addListener(_changed);
  }

  void _changed() => setState(() {});

  @override
  void dispose() {
    widget.filters.removeListener(_changed);
    _q.dispose();
    super.dispose();
  }

  RecipeFilters get f => widget.filters.value;
  void _set(RecipeFilters v) => widget.filters.value = v;

  Widget _row(
    String name,
    int count,
    bool on,
    VoidCallback onTap, {
    double inset = 0,
    Widget? before,
  }) {
    final off = count == 0 && !on;
    return MergeSemantics(
      child: InkWell(
        onTap: off ? null : onTap,
        child: Padding(
          padding: EdgeInsets.only(left: inset),
          child: Row(
            children: [
              ?before,
              SizedBox(
                width: 34,
                height: 40,
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: IgnorePointer(
                    child: SizedBox.square(
                      dimension: 22,
                      child: Checkbox(value: on, onChanged: (_) {}),
                    ),
                  ),
                ),
              ),
              Expanded(child: Text(name, style: off ? context.muted : null)),
              Text('$count', style: context.small),
            ],
          ),
        ),
      ),
    );
  }

  /// The tree of a section: what is under something shows when it is folded out.
  List<Widget> _tree(List<IngredientChoice> all, {required bool found}) {
    final out = <Widget>[];
    var hidden = 1 << 30;
    for (final (i, c) in all.indexed) {
      if (c.depth > hidden) continue;
      hidden = 1 << 30;
      final parent = i + 1 < all.length && all[i + 1].depth > c.depth;
      final open = _open.contains(c.id);
      if (parent && !open) hidden = c.depth;
      out.add(
        _row(
          c.name,
          c.count,
          f.ingredients.contains(c.id),
          () => _set(f.flipIngredient(c.id)),
          inset: 22.0 * c.depth,
          before: found
              ? null
              : SizedBox(
                  width: 30,
                  child: !parent
                      ? null
                      : IconButton(
                          icon: Icon(
                            open ? Ic.chevronDown : Ic.chevronRight,
                            size: 16,
                          ),
                          tooltip: c.name,
                          padding: EdgeInsets.zero,
                          constraints: const BoxConstraints.tightFor(
                            width: 30,
                            height: 40,
                          ),
                          onPressed: () => setState(
                            () => open ? _open.remove(c.id) : _open.add(c.id),
                          ),
                        ),
                ),
        ),
      );
    }
    return out;
  }

  /// One that would leave nothing can't be picked, only taken away.
  Widget _pick(String name, int count, bool on, VoidCallback onTap) =>
      Pick(name, on: on, count: count, onTap: count == 0 && !on ? null : onTap);

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader(
      watch: (f, _q.text),
      load: () async {
        final c = await core.filterChoices(
          filters: f,
          q: _q.text,
          today: today(),
        );
        widget.shown.value = c.shown;
        return c;
      },
      builder: (context, c) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (c.tags.isNotEmpty) ...[
            Heading(l.categories, top: 0),
            Chips(
              children: [
                for (final t in c.tags)
                  _pick(
                    t.name,
                    t.count,
                    f.tags.contains(t.id),
                    () => _set(f.flipTag(t.id)),
                  ),
              ],
            ),
          ],
          Heading(l.timeTitle),
          Chips(
            children: [
              for (final m in c.minutes)
                _pick(
                  l.maxMinutes('${m.minutes}'),
                  m.count,
                  f.minutes == m.minutes,
                  () => _set(
                    f.but(
                      minutes: () => f.minutes == m.minutes ? null : m.minutes,
                    ),
                  ),
                ),
            ],
          ),
          const SizedBox(height: 14),
          Fold(
            title: l.ingredients,
            size: FoldSize.large,
            edge: 0,
            open: _first.ingredients.isNotEmpty,
            trailing: f.ingredients.isEmpty ? null : '${f.ingredients.length}',
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                SearchField(
                  controller: _q,
                  hint: l.filterIngredients,
                  onChanged: (_) => setState(() {}),
                ),
                const SizedBox(height: 8),
                if (c.ingredients.isEmpty)
                  Padding(
                    padding: const EdgeInsets.all(16),
                    child: Text(l.noIngredientFound, style: context.small),
                  ),
                for (final s in c.ingredients)
                  if (s.name.isEmpty)
                    ..._tree(s.choices, found: true)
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
                      child: Column(children: _tree(s.choices, found: false)),
                    ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
