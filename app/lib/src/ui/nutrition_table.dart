import 'package:material_ui/material_ui.dart';

import '../recipes/recipe_card.dart' show gradeText;
import '../rust/third_party/frisk_core/app/view.dart';
import 'widgets.dart';

/// Values as on a package: the energy and where it comes from, the rows everyone looks
/// for, and the rest folded in under them.
class NutritionTable extends StatelessWidget {
  const NutritionTable(
    this.n, {
    super.key,
    required this.per,
    this.good = true,
    this.how = const [],
    this.all = false,
  });

  /// How it was counted: behind the small i.
  final List<String> how;

  /// Every value at once.
  final bool all;
  final NutritionView n;

  /// "per portion"
  final String per;

  /// With "Bra för dig" first.
  final bool good;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final f = context.frisk;
    final s = n.split;
    final parts = s == null
        ? const <(String, Color, double)>[]
        : [
            (l.protein, f.protein, s.protein),
            (l.fat, f.fat, s.fat),
            (l.carbs, f.carbs, s.carbs),
            if (s.alcohol > 0) (l.alcohol, f.alcohol, s.alcohol),
          ];
    // built only when shown: there are many
    final rest = Builder(
      builder: (context) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (n.more.isNotEmpty) _Rows(n.more),
          if (n.micro.isNotEmpty) ...[
            const SizedBox(height: 14),
            Row(
              children: [
                Expanded(
                  child: Text(
                    l.vitaminsMinerals,
                    style: context.text.titleSmall,
                  ),
                ),
                Text(
                  l.ofReference,
                  style: context.small.copyWith(fontWeight: FontWeight.w600),
                ),
              ],
            ),
            _Rows(n.micro, ri: true),
          ],
        ],
      ),
    );
    final table = ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 520),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Flexible(
                child: Text.rich(
                  TextSpan(
                    style: context.text.bodyLarge,
                    children: [
                      TextSpan(
                        text: n0(n.kcal),
                        style: context.text.headlineMedium,
                      ),
                      TextSpan(text: ' ${l.kcal}'),
                      TextSpan(
                        text: [
                          if (n.kj != null) ' · ${n0(n.kj!)} kJ',
                          if (per.isNotEmpty) ' $per',
                        ].join(),
                        style: TextStyle(color: f.muted),
                      ),
                    ],
                  ),
                ),
              ),
              if (parts.isNotEmpty || how.isNotEmpty)
                Info(
                  l.howCounted,
                  [...how, if (parts.isNotEmpty) l.splitNote].join('\n\n'),
                  low: true,
                ),
            ],
          ),
          const SizedBox(height: 10),
          if (parts.isNotEmpty) ...[
            ExcludeSemantics(
              child: Row(
                spacing: 2,
                children: [
                  for (final (_, color, pct) in parts)
                    if (pct >= 0.5)
                      Expanded(
                        flex: (pct * 10).round(),
                        child: Container(
                          height: 10,
                          decoration: BoxDecoration(
                            color: color,
                            borderRadius: BorderRadius.circular(4),
                          ),
                        ),
                      ),
                ],
              ),
            ),
            const SizedBox(height: 6),
            Wrap(
              spacing: 16,
              runSpacing: 4,
              children: [
                for (final (name, color, pct) in parts)
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: 6,
                    children: [
                      Dot(color),
                      Text(
                        '$name ${pct.round()} %',
                        style: context.small.copyWith(fontSize: 14),
                      ),
                    ],
                  ),
              ],
            ),
            const SizedBox(height: 10),
          ],
          _Rows(n.main),
          if (n.more.isNotEmpty || n.micro.isNotEmpty)
            if (all)
              Padding(padding: const EdgeInsets.only(top: 14), child: rest)
            else
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Fold(
                  size: FoldSize.small,
                  title: l.allNutrients,
                  child: rest,
                ),
              ),
        ],
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (good) GoodForYou(n),
        // narrower than a page: a name and its amount belong together
        Align(alignment: Alignment.topLeft, child: table),
      ],
    );
  }
}

class _Rows extends StatelessWidget {
  const _Rows(this.rows, {this.ri = false});
  final List<NutrientRow> rows;
  final bool ri;

  @override
  Widget build(BuildContext context) {
    final style = context.even(context.text.bodyMedium!.copyWith(fontSize: 15));
    return Column(
      children: [
        for (final r in rows)
          MergeSemantics(
            child: Container(
              padding: EdgeInsets.only(left: r.sub ? 14 : 0, top: 7, bottom: 7),
              decoration: BoxDecoration(
                border: Border(bottom: BorderSide(color: context.frisk.line)),
              ),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      r.name,
                      style: r.sub
                          ? style.copyWith(color: context.frisk.muted)
                          : style.copyWith(fontWeight: FontWeight.w600),
                    ),
                  ),
                  Text(r.amount, style: style),
                  if (ri)
                    SizedBox(
                      width: 64,
                      child: Text(
                        r.ri,
                        textAlign: TextAlign.end,
                        style: style.copyWith(color: context.frisk.muted),
                      ),
                    ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}

/// "Bra för dig": how nourishing something is, and what there is much of.
class GoodForYou extends StatelessWidget {
  const GoodForYou(this.n, {super.key});
  final NutritionView n;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    if (n.grade == null && n.richIn.isEmpty && n.much.isEmpty) {
      return const SizedBox.shrink();
    }
    final style = context.even(context.text.bodyMedium!.copyWith(fontSize: 15));
    return Container(
      margin: const EdgeInsets.only(bottom: 16),
      padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
      decoration: BoxDecoration(
        color: context.frisk.soft,
        borderRadius: radius,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 3,
        children: [
          Wrap(
            spacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(
                l.goodForYou,
                style: style.copyWith(fontWeight: FontWeight.w700),
              ),
              if (n.treat)
                Mark(l.treat, treat: true)
              else if (n.grade != null)
                Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 9,
                    vertical: 2,
                  ),
                  decoration: ShapeDecoration(
                    color: context.colors.primaryContainer,
                    shape: const StadiumBorder(),
                  ),
                  child: Text(
                    gradeText(l, n.grade!),
                    style: context.text.labelMedium!.copyWith(
                      fontSize: 13,
                      fontWeight: FontWeight.w700,
                      color: n.grade == 'poor'
                          ? context.frisk.copper
                          : context.colors.primary,
                    ),
                  ),
                ),
            ],
          ),
          if (n.richIn.isNotEmpty)
            Text(l.richIn(n.richIn.join(', ')), style: style),
          if (n.much.isNotEmpty)
            Text(
              l.muchOf(n.much.join(', ')),
              style: style.copyWith(color: context.frisk.copper),
            ),
        ],
      ),
    );
  }
}

/// "Näringsvärde per 100 g".
class NutritionHead extends StatelessWidget {
  const NutritionHead(this.per, {super.key});
  final String per;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 26, bottom: 10),
    child: Semantics(
      header: true,
      child: Text.rich(
        TextSpan(
          text: '${context.l10n.nutrition} ',
          style: context.text.titleLarge!.copyWith(fontSize: 22),
          children: [
            TextSpan(
              text: per,
              style: context.small.copyWith(fontWeight: FontWeight.w700),
            ),
          ],
        ),
      ),
    ),
  );
}
