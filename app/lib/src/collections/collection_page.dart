import 'package:flutter/foundation.dart';
import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../lists/list_page.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../sync/peers.dart';
import '../ui/widgets.dart';
import 'add_dish_page.dart';
import 'collection_sheets.dart';

Future<void> openCollection(BuildContext context, String id) => Navigator.push(
  context,
  MaterialPageRoute(builder: (_) => CollectionPage(id: id)),
);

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

  Future<void> _delete(BuildContext context, CollectionView c) async {
    final l = context.l10n;
    if (!await confirm(
          context,
          l.removeCollection,
          help: [
            l.removeCollectionHelp,
            if (c.shared.isNotEmpty) l.removeShared,
          ].join(' '),
        ) ||
        !context.mounted) {
      return;
    }
    Navigator.pop(context);
    await core.deleteCollection(id: id);
    Changes.instance.bump();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<CollectionView>(
      load: () => core.collectionView(id: id, today: today()),
      builder: (context, c) {
        final empty = c.days.every((d) => d.items.isEmpty);
        return Scaffold(
          appBar: AppBar(
            title: Text(c.name),
            actions: [
              IconButton(
                icon: const Icon(Icons.shopping_cart_outlined),
                tooltip: l.allToList,
                onPressed: empty
                    ? null
                    : () => addToList(
                        context,
                        (list) => core.addCollectionToList(
                          list: list,
                          collection: id,
                        ),
                      ),
              ),
              PopupMenuButton<void>(
                itemBuilder: (_) => [
                  PopupMenuItem(
                    onTap: () => editCollection(context, now: c),
                    child: Text(l.edit),
                  ),
                  PopupMenuItem(
                    onTap: () => shareSheet(context, id, collection: true),
                    child: Text(l.shareWith),
                  ),
                  PopupMenuItem(
                    onTap: () => _delete(context, c),
                    child: Text(l.remove),
                  ),
                ],
              ),
            ],
          ),
          floatingActionButton: FloatingActionButton.extended(
            heroTag: null,
            onPressed: () => openAddDish(context, c, c.nextDay),
            icon: const Icon(Icons.add),
            label: Text(l.add),
          ),
          body: PageList(
            maxWidth: 640,
            children: [
              if (c.shared.isNotEmpty)
                Padding(
                  padding: const EdgeInsets.only(bottom: 8),
                  child: Text(
                    l.sharedWith(c.shared.map((f) => f.title).join(', ')),
                    style: context.small,
                  ),
                ),
              ...c.byDay
                  ? [
                      if (c.weekNumber != null &&
                          !c.name.contains('${c.weekNumber}'))
                        Text(l.weekN('${c.weekNumber}'), style: context.small),
                      if (c.emptyDays > 0)
                        Align(
                          alignment: Alignment.centerLeft,
                          child: OutlinedButton.icon(
                            onPressed: () => suggestFor(context, id, null),
                            icon: const Icon(Icons.auto_awesome_outlined),
                            label: Text(l.suggestDays(c.emptyDays)),
                          ),
                        ),
                      for (final d in c.days)
                        if (d.weekday != null || d.items.isNotEmpty)
                          _Day(c, d, key: ValueKey(d.weekday)),
                    ]
                  : empty
                  ? [
                      Empty(
                        icon: Icons.bookmark_border,
                        title: l.emptyCollection,
                        help: l.emptyCollectionHelp,
                      ),
                    ]
                  : [
                      for (final i in c.days.first.items)
                        _Item(c, c.days.first, i, key: ValueKey(i.id)),
                    ],
            ],
          ),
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
    final name = day == null
        ? l.noDayYet
        : toBeginningOfSentenceCase(weekdayName(day));
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: DragTarget<CollectionItemView>(
        onAcceptWithDetails: (x) => change(
          context,
          () => core.moveCollectionItem(id: x.data.id, weekday: day),
        ),
        builder: (context, over, _) => AnimatedContainer(
          duration: const Duration(milliseconds: 120),
          padding: const EdgeInsets.fromLTRB(14, 4, 4, 6),
          decoration: BoxDecoration(
            color: over.isNotEmpty
                ? context.colors.primaryContainer
                : context.frisk.soft,
            borderRadius: BorderRadius.circular(14),
            border: Border.all(
              color: d.today ? context.colors.primary : Colors.transparent,
              width: 1.5,
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Expanded(
                    child: Semantics(
                      header: true,
                      child: Text.rich(
                        TextSpan(
                          text: name,
                          style: context.text.titleMedium!.copyWith(
                            color: d.past ? context.frisk.muted : null,
                          ),
                          children: [
                            if (d.date != null)
                              TextSpan(
                                text:
                                    '  ${d.today ? l.today.toLowerCase() : shortDay(d.date!)}',
                                style: context.small.copyWith(
                                  color: d.today
                                      ? context.colors.primary
                                      : null,
                                  letterSpacing: 0,
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ),
                  IconButton(
                    icon: const Icon(Icons.add),
                    color: context.colors.primary,
                    tooltip: l.addOn(name.toLowerCase()),
                    onPressed: () => openAddDish(context, c, day),
                  ),
                ],
              ),
              if (d.items.isEmpty)
                Padding(
                  padding: const EdgeInsets.only(bottom: 8),
                  child: Text(l.nothingPlanned, style: context.small),
                ),
              for (final i in d.items) _Item(c, d, i, key: ValueKey(i.id)),
            ],
          ),
        ),
      ),
    );
  }
}

/// A dish: tapped to open its recipe, dragged to another place (press and hold on a
/// touch screen), or moved and changed from its menu.
class _Item extends StatefulWidget {
  const _Item(this.c, this.d, this.i, {super.key});
  final CollectionView c;
  final CollectionDay d;
  final CollectionItemView i;

  @override
  State<_Item> createState() => _ItemState();
}

class _ItemState extends State<_Item> with AutomaticKeepAliveClientMixin {
  /// Something is held over this one: above its middle or below.
  bool? _above;
  bool _dragging = false;
  EdgeDraggingAutoScroller? _scroller;

  // the page may scroll far from where the drag began
  @override
  bool get wantKeepAlive => _dragging;

  bool _isAbove(Offset at) {
    final box = context.findRenderObject()! as RenderBox;
    return box.globalToLocal(at).dy < box.size.height / 2;
  }

  void _drop(CollectionItemView x, bool above) {
    final items = widget.d.items;
    final at = items.indexWhere((i) => i.id == widget.i.id);
    var before = above ? widget.i : items.elementAtOrNull(at + 1);
    // just below its own place: stays before the one after it
    if (before?.id == x.id) before = items.elementAtOrNull(at + 2);
    change(
      context,
      () => core.moveCollectionItem(
        id: x.id,
        weekday: widget.d.weekday,
        before: before?.id,
      ),
    );
  }

  void _drag(bool on) {
    _dragging = on;
    updateKeepAlive();
    if (on) {
      _scroller = EdgeDraggingAutoScroller(
        Scrollable.of(context),
        velocityScalar: 30,
      );
    } else {
      _scroller?.stopAutoScroll();
    }
  }

  void _moved(DragUpdateDetails u) => _scroller?.startAutoScrollIfNecessary(
    Rect.fromCenter(center: u.globalPosition, width: 1, height: 140),
  );

  @override
  Widget build(BuildContext context) {
    super.build(context);
    // its own material: a ripple would end up under the day's colour
    final row = Material(type: MaterialType.transparency, child: _row(context));
    final held = Transform.translate(
      offset: const Offset(-28, -28),
      child: Material(
        elevation: 6,
        borderRadius: BorderRadius.circular(12),
        color: context.colors.surface,
        child: Padding(
          padding: const EdgeInsets.all(10),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 260),
            child: Text(widget.i.title, style: context.text.titleSmall),
          ),
        ),
      ),
    );
    final left = Opacity(opacity: 0.35, child: row);
    // a mouse drags at once; a finger scrolls, unless it is held still first
    final mouse = switch (defaultTargetPlatform) {
      TargetPlatform.linux ||
      TargetPlatform.macOS ||
      TargetPlatform.windows => true,
      _ => false,
    };
    return DragTarget<CollectionItemView>(
      onWillAcceptWithDetails: (x) => x.data.id != widget.i.id,
      onMove: (x) {
        final above = _isAbove(x.offset);
        if (above != _above) setState(() => _above = above);
      },
      onLeave: (_) => setState(() => _above = null),
      onAcceptWithDetails: (x) {
        final above = _isAbove(x.offset);
        setState(() => _above = null);
        _drop(x.data, above);
      },
      builder: (context, _, _) => DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(
          border: Border(
            top: _line(context, _above == true),
            bottom: _line(context, _above == false),
          ),
        ),
        child: mouse
            ? Draggable(
                data: widget.i,
                dragAnchorStrategy: pointerDragAnchorStrategy,
                feedback: held,
                childWhenDragging: left,
                onDragStarted: () => _drag(true),
                onDragUpdate: _moved,
                onDragEnd: (_) => _drag(false),
                child: row,
              )
            : LongPressDraggable(
                data: widget.i,
                delay: const Duration(milliseconds: 350),
                dragAnchorStrategy: pointerDragAnchorStrategy,
                feedback: held,
                childWhenDragging: left,
                onDragStarted: () => _drag(true),
                onDragUpdate: _moved,
                onDragEnd: (_) => _drag(false),
                child: row,
              ),
      ),
    );
  }

  BorderSide _line(BuildContext context, bool on) => BorderSide(
    color: on ? context.colors.primary : Colors.transparent,
    width: 2,
  );

  Widget _row(BuildContext context) {
    final l = context.l10n;
    final i = widget.i;
    final recipe = i.recipeId;
    return ListTile(
      contentPadding: EdgeInsets.zero,
      leading: SizedBox.square(
        dimension: 52,
        child: ClipRRect(
          borderRadius: BorderRadius.circular(10),
          child: recipe == null
              ? ColoredBox(
                  color: context.colors.primaryContainer,
                  child: Icon(
                    Icons.notes,
                    color: context.colors.primary.withValues(alpha: 0.6),
                  ),
                )
              : Photo(i.photo, pixels: 200),
        ),
      ),
      title: Text(i.title),
      subtitle: recipe == null
          ? null
          : Text(
              [
                if (i.servings > 0 && (widget.c.byDay || i.ownServings != null))
                  '${numText(i.servings)} ${i.servingsLabel}',
                if (i.minutes != null) l.minutes('${i.minutes}'),
                if (i.kcal != null) l.kcalValue(n0(i.kcal!)),
              ].join(' · '),
              style: context.small,
            ),
      trailing: IconButton(
        icon: const Icon(Icons.more_vert),
        color: context.frisk.muted,
        tooltip: l.changeDish(i.title),
        onPressed: () => showAppSheet<void>(
          context,
          (_) => _ItemSheet(collection: widget.c.id, id: i.id),
        ),
      ),
      onTap: recipe == null
          ? null
          : () => openRecipe(context, recipe, servings: i.ownServings),
    );
  }
}

/// A dish's servings, day and place, and taking it away.
class _ItemSheet extends StatelessWidget {
  const _ItemSheet({required this.collection, required this.id});
  final String collection, id;

  Future<void> _remove(BuildContext context, CollectionItemView i) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    if (!await change(context, () => core.removeCollectionItem(id: id))) return;
    if (context.mounted) Navigator.pop(context);
    say(
      messenger,
      l.removedDish(i.title),
      action: SnackBarAction(
        label: l.undo,
        onPressed: () async {
          await core.restoreCollectionItem(id: id);
          Changes.instance.bump();
        },
      ),
    );
  }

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
        final i = day.items[at];
        void place(int? weekday, String? before) => change(
          context,
          () =>
              core.moveCollectionItem(id: id, weekday: weekday, before: before),
        );
        void servings(double n) =>
            change(context, () => core.setItemServings(id: id, servings: n));
        return SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(i.title, style: context.text.titleLarge),
              if (i.servings > 0)
                Row(
                  children: [
                    Expanded(
                      child: Text(
                        '${numText(i.servings)} ${i.servingsLabel}',
                        style: context.text.labelLarge,
                      ),
                    ),
                    IconButton(
                      icon: const Icon(Icons.remove_circle_outline),
                      tooltip: l.less,
                      onPressed: i.servings <= i.step
                          ? null
                          : () => servings(i.servings - i.step),
                    ),
                    IconButton(
                      icon: const Icon(Icons.add_circle_outline),
                      tooltip: l.more,
                      onPressed: () => servings(i.servings + i.step),
                    ),
                  ],
                ),
              if (day.items.length > 1)
                Row(
                  children: [
                    Expanded(
                      child: Text(l.order, style: context.text.labelLarge),
                    ),
                    IconButton(
                      icon: const Icon(Icons.arrow_upward),
                      tooltip: l.moveUp,
                      onPressed: at == 0
                          ? null
                          : () => place(day.weekday, day.items[at - 1].id),
                    ),
                    IconButton(
                      icon: const Icon(Icons.arrow_downward),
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
              if (c.byDay) ...[
                const SizedBox(height: 8),
                DayChips(
                  selected: day.weekday,
                  none: day.weekday == null,
                  onPicked: (d) {
                    if (d != day.weekday) place(d, null);
                  },
                ),
              ],
              const SizedBox(height: 12),
              TextButton.icon(
                onPressed: () => _remove(context, i),
                icon: const Icon(Icons.delete_outline),
                label: Text(l.remove),
              ),
            ],
          ),
        );
      },
    );
  }
}
