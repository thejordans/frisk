import 'package:material_ui/material_ui.dart';

import '../collections/collection_sheets.dart';
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'recipe_page.dart';

/// A recipe's photo, what is known of it at a glance, and a button to save it.
class RecipeTile extends StatelessWidget {
  const RecipeTile(this.c, {super.key, this.ink});
  final RecipeCard c;

  /// The colour of the words, on the band.
  final Color? ink;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final narrow = context.narrow;
    final small = context.text.labelSmall!.copyWith(
      letterSpacing: 0.8,
      color: ink?.withValues(alpha: 0.75) ?? context.frisk.muted,
    );
    final facts = [
      if (c.minutes != null) l.minutes('${c.minutes}'),
      if (c.points != null) l.pointsValue(n0(c.points!)),
      if (c.kcal != null) l.kcalValue(n0(c.kcal!)),
    ].join(' · ');
    return Stack(
      children: [
        Semantics(
          button: true,
          child: InkWell(
            borderRadius: radius,
            onTap: () => openRecipe(context, c.id),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                AspectRatio(
                  aspectRatio: 4 / 3,
                  child: ClipRRect(borderRadius: radius, child: Photo(c.photo)),
                ),
                Padding(
                  padding: const EdgeInsets.fromLTRB(2, 10, 2, 0),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      if (c.value != null)
                        Text(
                          c.value!,
                          style: context.text.titleSmall!.copyWith(
                            fontSize: 14,
                            color: context.colors.primary,
                          ),
                        ),
                      if (facts.isNotEmpty ||
                          c.colors.isNotEmpty ||
                          c.treat ||
                          c.grade.isNotEmpty)
                        Padding(
                          padding: const EdgeInsets.only(bottom: 2),
                          child: Wrap(
                            spacing: 6,
                            runSpacing: 3,
                            crossAxisAlignment: WrapCrossAlignment.center,
                            children: [
                              if (facts.isNotEmpty)
                                Text(
                                  facts.toUpperCase(),
                                  semanticsLabel: facts,
                                  style: small,
                                ),
                              if (c.colors.isNotEmpty) ColorDots(c.colors),
                              if (c.treat)
                                Mark(l.treat, treat: true)
                              else if (c.grade.isNotEmpty)
                                Mark(gradeText(l, c.grade)),
                            ],
                          ),
                        ),
                      Text(
                        c.title,
                        maxLines: 3,
                        overflow: TextOverflow.ellipsis,
                        style: context.text.titleSmall!.copyWith(
                          fontSize: narrow ? 15 : 18,
                          color: ink,
                        ),
                      ),
                      if (c.stars != null)
                        Padding(
                          padding: const EdgeInsets.only(top: 4),
                          child: StarRow(c.stars!.toDouble(), size: 14),
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
        Positioned(
          top: 0,
          right: 0,
          child: GestureDetector(
            // just beside it is still it, and not the recipe under
            behavior: HitTestBehavior.opaque,
            excludeFromSemantics: true,
            onTap: () => saveRecipeIn(context, recipe: c.id, title: c.title),
            child: Padding(
              padding: EdgeInsets.all(narrow ? 8 : 10),
              child: Material(
                color: const Color(0xEBFFFFFF),
                shape: const CircleBorder(),
                elevation: 2,
                child: IconButton(
                  constraints: BoxConstraints.tightFor(
                    width: narrow ? 36 : 38,
                    height: narrow ? 36 : 38,
                  ),
                  padding: EdgeInsets.zero,
                  style: IconButton.styleFrom(
                    minimumSize: const Size.square(34),
                  ),
                  icon: Icon(
                    c.saved ? Ic.bookmarkFill : Ic.bookmark,
                    size: 18,
                    color: const Color(0xFF1B2420),
                  ),
                  tooltip: l.saveRecipe(c.title),
                  onPressed: () =>
                      saveRecipeIn(context, recipe: c.id, title: c.title),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

String gradeText(L10n l, String grade) => switch (grade) {
  'rich' => l.gradeRich,
  'good' => l.gradeGood,
  'fair' => l.gradeFair,
  _ => l.gradePoor,
};

/// Five stars, `n` of them full.
class StarRow extends StatelessWidget {
  const StarRow(this.n, {super.key, this.size = 20});
  final double n, size;

  @override
  Widget build(BuildContext context) => Semantics(
    label: context.l10n.starsN(numText(n)),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 1,
      children: [
        for (var i = 1; i <= 5; i++)
          Icon(
            Ic.star,
            size: size,
            color: i <= n ? context.frisk.copper : context.frisk.starEmpty,
          ),
      ],
    ),
  );
}
