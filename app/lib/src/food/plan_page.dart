import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../collections/collection_page.dart';
import '../collections/collection_sheets.dart';
import '../collections/collections_page.dart';
import '../lists/list_page.dart';
import '../recipes/filters.dart';
import '../recipes/recipe_page.dart';
import '../recipes/recipes_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'food_page.dart';

/// Asks what a new list is called (mostly after the day), and opens it.
Future<void> newList(BuildContext context) async {
  final name = await askText(
    context,
    context.l10n.newShoppingList,
    label: context.l10n.listName,
    initial: toBeginningOfSentenceCase(
      DateFormat('EEEE d MMM').format(DateTime.now()),
    ),
  );
  if (name == null || !context.mounted) return;
  String? id;
  await change(context, () async => id = await core.saveList(name: name));
  if (id != null && context.mounted) openList(context, id!);
}

typedef _Plan = ({
  List<CollectionSummary> all,
  CollectionView? week,
  List<ListSummary> lists,
  int saved,
});

/// Planera: this week's dinners, the shopping lists, and what one has saved.
class PlanPart extends StatefulWidget {
  const PlanPart({super.key});

  @override
  State<PlanPart> createState() => _PlanPartState();
}

class _PlanPartState extends State<PlanPart> {
  static const _few = 4;
  bool _allLists = false;

  Future<_Plan> _load() async {
    final all = await core.collections(today: today());
    final week = all.where((c) => c.thisWeek).firstOrNull;
    final lists = await core.lists();
    lists.sort((a, b) => (b.edited ?? 0).compareTo(a.edited ?? 0));
    return (
      all: all,
      week: week == null
          ? null
          : await core.collectionView(id: week.id, today: today()),
      lists: lists,
      saved: (await core.recipes(q: '')).where((r) => r.saved).length,
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<_Plan>(
      load: _load,
      builder: (context, p) {
        final next = [
          for (final c in p.all)
            if (c.group == 'menu' && !c.thisWeek) c,
        ];
        final others = [
          for (final c in p.all)
            if (c.group == 'other') c,
        ];
        final past = [
          for (final c in p.all)
            if (c.group == 'past') c,
        ];
        return FoodFrame(
          Food.plan,
          action: PageAction(
            l.add,
            null,
            menu: [
              Cmd(
                Ic.calendar,
                l.newWeekMenu,
                () => newCollection(context, plan: true),
              ),
              Cmd(Ic.cart, l.newShoppingList, () => newList(context)),
              Cmd(Ic.bookmark, l.newCollection, () => newCollection(context)),
            ],
          ),
          slivers: [
            SliverList.list(
              children: [
                Heading(l.thisWeekMenu, top: 0),
                if (p.week case final w?) ..._week(l, w) else _noWeek(l),
                for (final c in next)
                  _Go(
                    icon: Ic.calendar,
                    title: c.name,
                    detail: l.nDishes(c.count),
                    onTap: () => openCollection(context, c.id),
                  ),
                Heading(l.shoppingLists),
                if (p.lists.isEmpty) Text(l.listsEmpty, style: context.muted),
                for (final x in _allLists ? p.lists : p.lists.take(_few))
                  _Go(
                    icon: x.total > 0 && x.left == 0 ? Ic.check : Ic.cart,
                    title: x.name,
                    detail: listDetail(l, x),
                    shared: x.shared,
                    onTap: () => openList(context, x.id),
                  ),
                if (p.lists.length > _few)
                  Align(
                    alignment: Alignment.centerLeft,
                    child: TextButton(
                      style: TextButton.styleFrom(padding: EdgeInsets.zero),
                      onPressed: () => setState(() => _allLists = !_allLists),
                      child: Text(
                        _allLists
                            ? l.showFewer
                            : l.showAllN('${p.lists.length}'),
                      ),
                    ),
                  ),
                Heading(l.collections),
                if (p.saved > 0)
                  _Go(
                    icon: Ic.bookmark,
                    title: l.savedOnes,
                    detail: l.nRecipes(p.saved),
                    onTap: () =>
                        showRecipes(noFilters.but(collection: () => 'fav')),
                  )
                else if (others.isEmpty)
                  Text(l.noCollectionsHelp, style: context.muted),
                if (others.isNotEmpty) ...[
                  const SizedBox(height: 16),
                  CollectionGrid(others),
                ],
                if (past.isNotEmpty) ...[
                  const SizedBox(height: 18),
                  Fold(
                    title: l.pastWeeks,
                    trailing: '${past.length}',
                    child: Padding(
                      padding: const EdgeInsets.only(top: 8),
                      child: CollectionGrid(past),
                    ),
                  ),
                ],
              ],
            ),
          ],
        );
      },
    );
  }

  /// The dinners from today on, the first few, and the way to all of them.
  List<Widget> _week(L10n l, CollectionView w) {
    final ahead = [
      for (final d in w.days)
        if (!d.past)
          for (final x in d.items) (d, x),
    ];
    return [
      if (ahead.isEmpty)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 6),
          child: Text(l.nothingPlanned, style: context.muted),
        ),
      for (final (d, x) in ahead.take(_few))
        Hit(
          leading: ClipRRect(
            borderRadius: BorderRadius.circular(9),
            child: SizedBox.square(
              dimension: 42,
              child: Photo(x.photo, pixels: 126),
            ),
          ),
          title: x.title,
          detail: d.weekday == null
              ? ''
              : d.today
              ? l.today
              : toBeginningOfSentenceCase(weekdayName(d.weekday!)),
          value: x.kcal == null ? '' : l.kcalValue(n0(x.kcal!)),
          onTap: () => x.recipeId == null
              ? openCollection(context, w.id)
              : openRecipe(context, x.recipeId!, servings: x.servings),
        ),
      _Go(
        icon: Ic.calendar,
        title: l.wholeWeek(w.name.toLowerCase()),
        detail: '',
        onTap: () => openCollection(context, w.id),
      ),
    ];
  }

  Widget _noWeek(L10n l) => Panel(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 12,
      children: [
        Text(l.planThisWeekHelp, style: context.muted),
        OutlinedButton.icon(
          onPressed: () => newCollection(context, plan: true),
          icon: const Icon(Ic.calendar),
          label: Text(l.planThisWeek),
        ),
      ],
    ),
  );
}

/// A row that leads to a menu, a list or a collection.
class _Go extends StatelessWidget {
  const _Go({
    required this.icon,
    required this.title,
    required this.detail,
    required this.onTap,
    this.shared = const [],
  });
  final IconData icon;
  final String title, detail;
  final List<String> shared;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Hit(
    leading: SizedBox.square(
      dimension: 24,
      child: Icon(icon, size: 19, color: context.colors.primary),
    ),
    title: title,
    detail: [
      if (detail.isNotEmpty) detail,
      if (shared.isNotEmpty) shared.join(', '),
    ].join(' · '),
    goes: true,
    onTap: onTap,
  );
}
