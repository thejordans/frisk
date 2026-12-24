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

/// "Filtrera": every filter in groups that fold out, each choice with how many recipes it
/// would show. What is picked applies at once.
Future<void> openFilters(
  BuildContext context,
  ValueNotifier<RecipeFilters> filters,
) {
  final shown = ValueNotifier(0);
  return showSidePanel<void>(
    context,
    title: context.l10n.filter,
    builder: (_) => _Filters(filters, shown),
    actions: (context) => ListenableBuilder(
      listenable: Listenable.merge([filters, shown]),
      builder: (context, _) => Row(
        spacing: 10,
        children: [
          Expanded(
            child: OutlinedButton(
              onPressed: filters.value.picked == 0
                  ? null
                  : () => filters.value = filters.value.cleared(),
              child: Text(context.l10n.clearFilters),
            ),
          ),
          Expanded(
            child: FilledButton(
              onPressed: () => Navigator.pop(context),
              child: Text(context.l10n.showRecipes(shown.value)),
            ),
          ),
        ],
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

  /// One that would leave nothing can't be picked, only taken away.
  Widget _row(
    String name,
    int count,
    bool on,
    VoidCallback onTap, {
    bool one = false,
    double inset = 0,
    Widget? before,
  }) {
    final off = count == 0 && !on;
    return MergeSemantics(
      child: InkWell(
        onTap: off ? null : onTap,
        child: Padding(
          padding: EdgeInsets.fromLTRB(20 + inset, 0, 20, 0),
          child: Row(
            children: [
              ?before,
              SizedBox(
                width: 34,
                height: 40,
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: one
                      ? _Round(on)
                      : IgnorePointer(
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

  Widget _group(String title, bool picked, List<Widget> children) => Fold(
    title: title,
    size: FoldSize.large,
    open: picked,
    edge: 20,
    child: Column(children: children),
  );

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
      builder: (context, c) => ListView(
        padding: EdgeInsets.zero,
        children: [
          if (c.tags.isNotEmpty)
            _group(l.categories, _first.tags.isNotEmpty, [
              for (final t in c.tags)
                _row(
                  t.name,
                  t.count,
                  f.tags.contains(t.id),
                  () => _set(f.flipTag(t.id)),
                ),
            ]),
          _group(l.timeTitle, _first.minutes != null, [
            _row(
              l.allRecipes,
              c.all,
              f.minutes == null,
              () => _set(f.but(minutes: () => null)),
              one: true,
            ),
            for (final m in c.minutes)
              _row(
                l.maxMinutes('${m.minutes}'),
                m.count,
                f.minutes == m.minutes,
                () => _set(f.but(minutes: () => m.minutes)),
                one: true,
              ),
          ]),
          _group(l.ingredients, _first.ingredients.isNotEmpty, [
            Padding(
              padding: const EdgeInsets.fromLTRB(20, 0, 20, 8),
              child: SearchField(
                controller: _q,
                hint: l.filterIngredients,
                onChanged: (_) => setState(() {}),
              ),
            ),
            if (c.ingredients.isEmpty)
              Padding(
                padding: const EdgeInsets.all(16),
                child: Text(l.noIngredientFound, style: context.small),
              ),
            for (final s in c.ingredients)
              if (s.name.isEmpty)
                ..._tree(s.choices, found: true)
              else
                Padding(
                  padding: const EdgeInsets.only(left: 4),
                  child: Fold(
                    key: ValueKey(s.name),
                    head: Padding(
                      padding: const EdgeInsets.only(left: 16),
                      child: Text(s.name, style: context.text.titleSmall),
                    ),
                    trailing: switch (s.choices
                        .where((x) => f.ingredients.contains(x.id))
                        .length) {
                      0 => null,
                      final n => '$n',
                    },
                    child: Column(children: _tree(s.choices, found: false)),
                  ),
                ),
          ]),
          if (c.collections.isNotEmpty || c.special.isNotEmpty)
            _group(l.collections, _first.collection != null, [
              _row(
                l.allRecipes,
                c.all,
                f.collection == null,
                () => _set(f.but(collection: () => null)),
                one: true,
              ),
              for (final x in [...c.special, ...c.collections])
                _row(
                  x.name.isEmpty ? specialName(l, x.id) : x.name,
                  x.count,
                  f.collection == x.id,
                  () => _set(f.but(collection: () => x.id)),
                  one: true,
                ),
            ]),
        ],
      ),
    );
  }
}

/// One of several, chosen or not.
class _Round extends StatelessWidget {
  const _Round(this.on);
  final bool on;

  @override
  Widget build(BuildContext context) => Semantics(
    checked: on,
    inMutuallyExclusiveGroup: true,
    child: Container(
      width: 20,
      height: 20,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        border: Border.all(
          color: on ? context.colors.primary : context.frisk.muted,
          width: on ? 6 : 2,
        ),
      ),
    ),
  );
}
