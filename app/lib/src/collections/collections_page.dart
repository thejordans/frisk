import 'package:material_ui/material_ui.dart';

import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'collection_page.dart';
import 'collection_sheets.dart';

/// A new collection, or with `plan` a weekly menu.
Future<void> newCollection(BuildContext context, {bool plan = false}) async {
  final id = await editCollection(context, plan: plan);
  if (id != null && context.mounted) openCollection(context, id);
}

/// Collections as pictures of what is in them.
class CollectionGrid extends StatelessWidget {
  const CollectionGrid(this.list, {super.key});
  final List<CollectionSummary> list;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final wide = box.maxWidth > 560;
      final gap = wide ? 18.0 : 12.0;
      final n = wide
          ? ((box.maxWidth + gap) / (200 + gap)).floor().clamp(2, 5)
          : 2;
      final w = (box.maxWidth - gap * (n - 1)) / n;
      return Wrap(
        spacing: gap,
        runSpacing: 16,
        children: [
          for (final c in list)
            SizedBox(
              width: w,
              child: _Tile(c, width: w),
            ),
        ],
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
