import 'package:material_ui/material_ui.dart';

import '../recipes/recipes_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'collection_page.dart';
import 'collection_sheets.dart';

Future<void> newCollection(BuildContext context) async {
  final id = await editCollection(context);
  if (id != null && context.mounted) openCollection(context, id);
}

/// "Sparade": every collection; the menus for this week on, the plain ones, the weeks
/// before.
class CollectionsPage extends StatelessWidget {
  const CollectionsPage({super.key});

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final tabs = recipeTabs(l);
    final action = PageAction(l.newCollection, () => newCollection(context));
    return Loader<List<CollectionSummary>>(
      load: () => core.collections(today: today()),
      builder: (context, all) => AppPage(
        part: Part.recipes,
        tabs: tabs,
        title: l.savedTitle,
        maxWidth: 1040,
        action: action,
        wide: [
          FilledButton.icon(
            onPressed: action.onTap,
            icon: const Icon(Ic.plus),
            label: Text(action.label),
          ),
        ],
        slivers: all.isEmpty
            ? [
                SliverToBoxAdapter(
                  child: Empty(
                    icon: Ic.bookmark,
                    title: l.noCollections,
                    help: l.noCollectionsHelp,
                  ),
                ),
              ]
            : [
                for (final (group, name) in [
                  ('menu', l.weeklyMenus),
                  ('other', l.collections),
                  ('past', l.pastWeeks),
                ])
                  if (all.any((c) => c.group == group)) ...[
                    SliverToBoxAdapter(child: Heading(name, top: 14)),
                    _grid(context, [
                      for (final c in all)
                        if (c.group == group) c,
                    ]),
                    const SliverToBoxAdapter(child: SizedBox(height: 14)),
                  ],
              ],
      ),
    );
  }

  Widget _grid(BuildContext context, List<CollectionSummary> list) =>
      SliverLayoutBuilder(
        builder: (context, box) {
          final wide = box.crossAxisExtent > 560;
          final gap = wide ? 18.0 : 12.0;
          final n = wide
              ? ((box.crossAxisExtent + gap) / (230 + gap)).floor().clamp(2, 5)
              : 2;
          final w = (box.crossAxisExtent - gap * (n - 1)) / n;
          return SliverGrid.builder(
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
              crossAxisCount: n,
              mainAxisSpacing: 12,
              crossAxisSpacing: gap,
              mainAxisExtent:
                  w * 0.75 + MediaQuery.textScalerOf(context).scale(90),
            ),
            itemCount: list.length,
            itemBuilder: (context, i) => _Tile(list[i], width: w),
          );
        },
      );
}

class _Tile extends StatelessWidget {
  const _Tile(this.c, {required this.width});
  final CollectionSummary c;
  final double width;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Semantics(
      button: true,
      child: InkWell(
        borderRadius: radius,
        onTap: () => openCollection(context, c.id),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              height: width * 0.75,
              width: width,
              child: ClipRRect(borderRadius: radius, child: _Mosaic(c)),
            ),
            const SizedBox(height: 10),
            Text(
              c.name,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.titleSmall!.copyWith(fontSize: 17),
            ),
            Text(
              c.byDay ? l.nDishes(c.count) : l.nRecipes(c.count),
              style: context.small,
            ),
            const SizedBox(height: 6),
            if (c.byDay)
              Tag(
                c.thisWeek ? l.thisWeek : l.weeklyMenu,
                icon: Ic.calendar,
                plain: true,
              )
            else if (c.shared.isNotEmpty)
              Tag(
                c.shared.join(', '),
                icon: Ic.people,
                soft: true,
                plain: true,
              ),
          ],
        ),
      ),
    );
  }
}

/// Its photos: one, two beside each other, one large and two, or four.
class _Mosaic extends StatelessWidget {
  const _Mosaic(this.c);
  final CollectionSummary c;

  @override
  Widget build(BuildContext context) {
    final p = c.photos;
    if (p.isEmpty) {
      return ColoredBox(
        color: context.colors.primaryContainer,
        child: Center(
          child: Icon(
            c.byDay ? Ic.calendar : Ic.bookmark,
            size: 32,
            color: context.colors.primary.withValues(alpha: 0.6),
          ),
        ),
      );
    }
    Widget of(int i) => Expanded(child: Photo(p[i], pixels: 400));
    Widget column(List<int> at) => Expanded(
      child: Column(spacing: 2, children: [for (final i in at) of(i)]),
    );
    return switch (p.length) {
      1 => Photo(p[0], pixels: 640),
      2 => Row(spacing: 2, children: [of(0), of(1)]),
      3 => Row(
        spacing: 2,
        children: [
          Expanded(flex: 2, child: Photo(p[0], pixels: 400)),
          column(const [1, 2]),
        ],
      ),
      _ => Row(
        spacing: 2,
        children: [
          column(const [0, 2]),
          column(const [1, 3]),
        ],
      ),
    };
  }
}
