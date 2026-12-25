import 'package:flutter/semantics.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../lists/list_page.dart';
import '../recipes/recipe_page.dart';
import '../recipes/recipes_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/movable.dart';
import '../ui/widgets.dart';
import 'add_dish.dart';
import 'collection_sheets.dart';

Future<void> openCollection(BuildContext context, String id) =>
    pushPage(context, (_) => CollectionPage(id: id));

/// Says what was suggested for a menu, after adding it.
Future<void> suggestFor(BuildContext context, String id, int? weekday) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  List<String> added = const [];
  final ok = await change(
    context,
    () async => added = await core.suggestDishes(
      collection: id,
      weekday: weekday,
      today: today(),
    ),
  );
  if (ok) {
    say(messenger, switch (added.length) {
      0 => l.suggestNone,
      1 => l.suggested(added.single),
      final n => l.suggestedN('$n'),
    });
  }
}

/// A collection: one list, or a weekly menu's days.
class CollectionPage extends StatelessWidget {
  const CollectionPage({super.key, required this.id});
  final String id;

  /// Others have it too: that is asked first.
  Future<void> _remove(BuildContext context, CollectionView c) async {
    final l = context.l10n;
    if (c.shared.isNotEmpty &&
        !await confirm(context, l.removeCollection, help: l.removeShared)) {
      return;
    }
    if (!context.mounted) return;
    await takeAway(
      context,
      'collection',
      id,
      l.collectionRemoved(c.name),
      leave: true,
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<CollectionView>(
      load: () => core.collectionView(id: id, today: today()),
      builder: (context, c) {
        final count = c.days.fold(0, (n, d) => n + d.items.length);
        return AppPage(
          part: Part.food,
          food: Food.plan,
          id: 'collection/$id',
          back: l.navPlan,
          onBack: () => Frame.instance.goFood(Food.plan),
          title: c.name,
          sub: !c.byDay && c.shared.isEmpty
              ? null
              : Wrap(
                  spacing: 8,
                  runSpacing: 6,
                  children: [
                    if (c.byDay)
                      Tag(
                        c.weekNumber == null
                            ? l.weeklyMenu
                            : l.menuOfWeek('${c.weekNumber}'),
                        icon: Ic.calendar,
                        plain: true,
                      ),
                    if (c.shared.isNotEmpty)
                      Tag(
                        l.sharedWith(c.shared.map((f) => f.title).join(', ')),
                        icon: Ic.people,
                        soft: true,
                        plain: true,
                      ),
                  ],
                ),
          tools: [
            PageTool(
              Ic.cart,
              l.toShoppingList,
              () => count == 0
                  ? say(ScaffoldMessenger.of(context), l.emptyCollection)
                  : addToList(
                      context,
                      (list) =>
                          core.addCollectionToList(list: list, collection: id),
                      name: c.name,
                    ),
            ),
            PageTool(
              Ic.edit,
              c.byDay ? l.nameWeekShare : l.nameAndShare,
              () => editCollection(context, now: c),
              quiet: true,
            ),
            PageTool.more(l.moreToDo, [
              Cmd(
                Ic.trash,
                l.removeCollectionLong,
                () => _remove(context, c),
                danger: true,
              ),
            ]),
          ],
          action: PageAction(
            c.byDay ? l.addDish : l.addRecipeTo,
            () => openAddDish(context, c, c.nextDay),
          ),
          children: [
            if (count > 1)
              Padding(
                padding: const EdgeInsets.only(bottom: 12),
                child: Text(
                  hasMouse ? l.dragHintMouse : l.dragHint,
                  style: context.small,
                ),
              ),
            if (c.byDay) ...[
              if (c.emptyDays > 0)
                Padding(
                  padding: const EdgeInsets.only(bottom: 14),
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: OutlinedButton.icon(
                      onPressed: () => suggestFor(context, id, null),
                      icon: const Icon(Ic.sparkle),
                      label: Text(l.suggestDays(c.emptyDays)),
                    ),
                  ),
                ),
              for (final d in c.days)
                if (d.weekday != null || d.items.isNotEmpty)
                  _Day(c, d, key: ValueKey(d.weekday)),
            ] else ...[
              if (!context.narrow)
                Padding(
                  padding: const EdgeInsets.only(bottom: 14),
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: OutlinedButton.icon(
                      onPressed: () => openAddDish(context, c, null),
                      icon: const Icon(Ic.plus),
                      label: Text(l.addRecipeTo),
                    ),
                  ),
                ),
              if (count == 0)
                Empty(
                  icon: Ic.bookmark,
                  title: l.emptyCollection,
                  help: l.emptyCollectionHelp,
                ),
              for (final i in c.days.first.items)
                _Item(c, c.days.first, i, key: ValueKey(i.id)),
            ],
          ],
        );
      },
    );
  }
}

/// One day of a menu; a dish dropped on it goes last.
class _Day extends StatelessWidget {
  const _Day(this.c, this.d, {super.key});
  final CollectionView c;
  final CollectionDay d;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final day = d.weekday;
    final name = dayTitle(l, day, d.date);
    return Padding(
      padding: const EdgeInsets.only(bottom: 12),
      child: DragTarget<CollectionItemView>(
        onAcceptWithDetails: (x) => change(
          context,
          () => core.moveCollectionItem(id: x.data.id, weekday: day),
        ),
        builder: (context, over, _) => Opacity(
          opacity: d.past ? 0.7 : 1,
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 120),
            padding: context.narrow
                ? const EdgeInsets.fromLTRB(12, 12, 12, 8)
                : const EdgeInsets.fromLTRB(16, 14, 16, 10),
            decoration: BoxDecoration(
              color: over.isNotEmpty
                  ? context.colors.primaryContainer
                  : context.frisk.soft,
              borderRadius: radius,
              border: Border.all(
                color: d.today ? context.colors.primary : Colors.transparent,
                width: 1.5,
              ),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Row(
                  spacing: 10,
                  children: [
                    Expanded(
                      child: Wrap(
                        spacing: 10,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: [
                          Semantics(
                            header: true,
                            child: Text(name, style: context.text.titleMedium),
                          ),
                          if (d.today) Tag(l.today, plain: true),
                        ],
                      ),
                    ),
                    OutlinedButton.icon(
                      style: OutlinedButton.styleFrom(
                        minimumSize: const Size(0, 38),
                        padding: const EdgeInsets.symmetric(horizontal: 14),
                        textStyle: context.text.labelMedium,
                      ),
                      onPressed: () => openAddDish(context, c, day),
                      icon: const Icon(Ic.plus, size: 16),
                      label: Text(
                        l.add,
                        semanticsLabel: l.addOn(name.toLowerCase()),
                      ),
                    ),
                  ],
                ),
                if (d.items.isEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 4),
                    child: Text(l.nothingPlanned, style: context.small),
                  )
                else
                  const SizedBox(height: 6),
                for (final (n, i) in d.items.indexed)
                  Padding(
                    padding: EdgeInsets.only(top: n > 0 ? 2 : 0),
                    child: _Item(c, d, i, key: ValueKey(i.id)),
                  ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// "Måndag 14 dec.", or "Ingen dag än".
String dayTitle(L10n l, int? weekday, String? date) => weekday == null
    ? l.noDayYet
    : toBeginningOfSentenceCase(
        [weekdayName(weekday), if (date != null) shortDay(date)].join(' '),
      );

/// A dish: tapped to open its recipe, dragged to another place (press and hold on a
/// touch screen), or moved by the keyboard and screen readers from its own sheet.
class _Item extends StatelessWidget {
  const _Item(this.c, this.d, this.i, {super.key});
  final CollectionView c;
  final CollectionDay d;
  final CollectionItemView i;

  void _drop(BuildContext context, CollectionItemView x, bool above) {
    final items = d.items;
    final at = items.indexWhere((y) => y.id == i.id);
    var before = above ? i : items.elementAtOrNull(at + 1);
    // just below its own place: stays before the one after it
    if (before?.id == x.id) before = items.elementAtOrNull(at + 2);
    change(
      context,
      () => core.moveCollectionItem(
        id: x.id,
        weekday: d.weekday,
        before: before?.id,
      ),
    );
  }

  @override
  Widget build(BuildContext context) => Semantics(
    customSemanticsActions: {
      CustomSemanticsAction(label: context.l10n.moveDish): () => _move(context),
    },
    child: GestureDetector(
      onSecondaryTap: () => _move(context),
      child: Movable<CollectionItemView>(
        data: i,
        label: i.title,
        accepts: (x) => x.id != i.id,
        onDrop: (x, {required above}) => _drop(context, x, above),
        child: _row(context),
      ),
    ),
  );

  void _servings(BuildContext context, double n) =>
      change(context, () => core.setItemServings(id: i.id, servings: n));

  void _remove(BuildContext context) => takeAway(
    context,
    'collection_item',
    i.id,
    context.l10n.removedDish(i.title),
  );

  void _move(BuildContext context) => showAppSheet<void>(
    context,
    (_) => _MoveSheet(collection: c.id, id: i.id),
    title: i.title,
  );

  Widget _row(BuildContext context) {
    final l = context.l10n;
    final recipe = i.recipeId;
    final about = [
      if (i.minutes != null) l.minutes('${i.minutes}'),
      if (i.kcal != null) l.kcalValue(n0(i.kcal!)),
    ].join(' · ');
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 4),
      child: Material(
        color: context.frisk.surface,
        borderRadius: BorderRadius.circular(10),
        elevation: Theme.brightnessOf(context) == Brightness.light ? 1 : 0,
        clipBehavior: Clip.antiAlias,
        child: InkWell(
          onTap: recipe == null
              ? () => _move(context)
              : () => openRecipe(context, recipe, servings: i.ownServings),
          child: Padding(
            padding: const EdgeInsets.fromLTRB(8, 8, 0, 8),
            child: Row(
              children: [
                ClipRRect(
                  borderRadius: BorderRadius.circular(8),
                  child: SizedBox.square(
                    dimension: context.narrow ? 56 : 64,
                    child: recipe == null
                        ? ColoredBox(
                            color: context.colors.primaryContainer,
                            child: Icon(
                              Ic.list,
                              size: 20,
                              color: context.colors.primary,
                            ),
                          )
                        : Photo(i.photo, pixels: 200),
                  ),
                ),
                const SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 5,
                    children: [
                      Text(
                        i.title,
                        style: context.text.titleSmall!.copyWith(fontSize: 16),
                      ),
                      if (recipe == null)
                        TextButton.icon(
                          style: TextButton.styleFrom(
                            padding: EdgeInsets.zero,
                            minimumSize: const Size(0, 30),
                            textStyle: context.small.copyWith(
                              fontWeight: FontWeight.w600,
                            ),
                          ),
                          onPressed: () => newRecipe(context, title: i.title),
                          icon: const Icon(Ic.plus, size: 15),
                          label: Text(l.createRecipe),
                        )
                      else
                        Wrap(
                          spacing: 8,
                          runSpacing: 6,
                          crossAxisAlignment: WrapCrossAlignment.center,
                          children: [
                            if (about.isNotEmpty)
                              Text(about, style: context.small),
                            if (i.servings > 0 &&
                                (c.byDay || i.ownServings != null))
                              Counter(
                                small: true,
                                value: numText(i.servings),
                                label: i.servingsLabel,
                                onLess: i.servings <= i.step
                                    ? null
                                    : () => _servings(
                                        context,
                                        i.servings - i.step,
                                      ),
                                onMore: () =>
                                    _servings(context, i.servings + i.step),
                              ),
                          ],
                        ),
                    ],
                  ),
                ),
                IconButton(
                  icon: const Icon(Ic.close),
                  tooltip: '${l.remove}: ${i.title}',
                  onPressed: () => _remove(context),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// A dish's day and place, without dragging: a right click, a screen reader's action, or
/// a tap on what isn't a recipe.
class _MoveSheet extends StatelessWidget {
  const _MoveSheet({required this.collection, required this.id});
  final String collection, id;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<CollectionView>(
      load: () => core.collectionView(id: collection, today: today()),
      builder: (context, c) {
        final day = c.days
            .where((d) => d.items.any((i) => i.id == id))
            .firstOrNull;
        // just taken away
        if (day == null) return const SizedBox(height: 120);
        final at = day.items.indexWhere((i) => i.id == id);
        void place(int? weekday, String? before) => change(
          context,
          () =>
              core.moveCollectionItem(id: id, weekday: weekday, before: before),
        );
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 14,
          children: [
            if (c.byDay)
              DayChips(
                c,
                selected: day.weekday,
                onPicked: (d) {
                  if (d != day.weekday) place(d, null);
                },
              ),
            if (day.items.length > 1)
              Row(
                spacing: 8,
                children: [
                  Expanded(child: Text(l.order)),
                  IconButton(
                    icon: const Icon(Ic.arrowUp),
                    tooltip: l.moveUp,
                    onPressed: at == 0
                        ? null
                        : () => place(day.weekday, day.items[at - 1].id),
                  ),
                  IconButton(
                    icon: const Icon(Ic.arrowDown),
                    tooltip: l.moveDown,
                    onPressed: at == day.items.length - 1
                        ? null
                        : () => place(
                            day.weekday,
                            day.items.elementAtOrNull(at + 2)?.id,
                          ),
                  ),
                ],
              ),
          ],
        );
      },
    );
  }
}
