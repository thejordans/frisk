import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'collection_page.dart';
import 'collection_sheets.dart';

Future<void> openCollections(BuildContext context) => Navigator.push(
  context,
  MaterialPageRoute(builder: (_) => const CollectionsPage()),
);

/// Every collection: the menus for this week on, the plain ones, the weeks before.
class CollectionsPage extends StatelessWidget {
  const CollectionsPage({super.key});

  Future<void> _new(BuildContext context) async {
    final id = await editCollection(context);
    if (id != null && context.mounted) openCollection(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(title: Text(l.collections)),
      floatingActionButton: FloatingActionButton.extended(
        heroTag: null,
        onPressed: () => _new(context),
        icon: const Icon(Icons.add),
        label: Text(l.newCollection),
      ),
      body: Loader<List<CollectionSummary>>(
        load: () => core.collections(today: today()),
        builder: (context, all) => all.isEmpty
            ? PageList(
                children: [
                  Empty(
                    icon: Icons.bookmarks_outlined,
                    title: l.noCollections,
                    help: l.noCollectionsHelp,
                  ),
                ],
              )
            : CustomScrollView(
                slivers: [
                  for (final (group, name) in [
                    ('menu', l.weeklyMenus),
                    ('other', l.collections),
                    ('past', l.pastWeeks),
                  ])
                    if (all.any((c) => c.group == group)) ...[
                      SliverPadding(
                        padding: const EdgeInsets.symmetric(horizontal: 16),
                        sliver: SliverToBoxAdapter(child: Heading(name)),
                      ),
                      _grid(context, [
                        for (final c in all)
                          if (c.group == group) c,
                      ]),
                    ],
                  const SliverToBoxAdapter(child: SizedBox(height: 96)),
                ],
              ),
      ),
    );
  }

  Widget _grid(BuildContext context, List<CollectionSummary> list) =>
      SliverPadding(
        padding: const EdgeInsets.symmetric(horizontal: 16),
        sliver: SliverGrid.builder(
          gridDelegate: SliverGridDelegateWithMaxCrossAxisExtent(
            maxCrossAxisExtent: 260,
            mainAxisSpacing: 16,
            crossAxisSpacing: 14,
            mainAxisExtent: 140 + MediaQuery.textScalerOf(context).scale(46),
          ),
          itemCount: list.length,
          itemBuilder: (context, i) => _Tile(list[i]),
        ),
      );
}

class _Tile extends StatelessWidget {
  const _Tile(this.c);
  final CollectionSummary c;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Semantics(
      button: true,
      child: InkWell(
        borderRadius: BorderRadius.circular(14),
        onTap: () => openCollection(context, c.id),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            SizedBox(
              height: 130,
              width: double.infinity,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(14),
                child: _Mosaic(c),
              ),
            ),
            const SizedBox(height: 8),
            Text(
              c.name,
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.text.titleSmall!.copyWith(
                fontWeight: FontWeight.w700,
              ),
            ),
            Text(
              [
                if (c.thisWeek) l.thisWeek,
                [
                  c.byDay ? l.nDishes(c.count) : l.nRecipes(c.count),
                  if (c.shared.isNotEmpty) l.sharedWith(c.shared.join(', ')),
                ].join(' · '),
              ].join(' · '),
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: context.small.copyWith(
                color: c.thisWeek ? context.colors.primary : null,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Up to four of its photos: side by side, then two rows.
class _Mosaic extends StatelessWidget {
  const _Mosaic(this.c);
  final CollectionSummary c;

  @override
  Widget build(BuildContext context) {
    if (c.photos.isEmpty) {
      return ColoredBox(
        color: context.colors.primaryContainer,
        child: Center(
          child: Icon(
            c.byDay ? Icons.calendar_month_outlined : Icons.bookmark_border,
            size: 32,
            color: context.colors.primary.withValues(alpha: 0.6),
          ),
        ),
      );
    }
    Widget row(List<PhotoView> photos) => Expanded(
      child: Row(
        spacing: 2,
        children: [
          for (final p in photos) Expanded(child: Photo(p, pixels: 400)),
        ],
      ),
    );
    final p = c.photos;
    return Column(
      spacing: 2,
      children: p.length == 4
          ? [row(p.sublist(0, 2)), row(p.sublist(2))]
          : [row(p)],
    );
  }
}
