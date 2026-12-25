import 'package:intl/intl.dart';
import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../ui/widgets.dart';

/// Which ingredients to show first: those with the most or least of a nutrient, per 100 g
/// or per 100 kcal, of one kind of food or all. No nutrient: the library as it is.
@immutable
class Rank {
  const Rank({
    this.nutrient,
    this.least = false,
    this.perKcal = false,
    this.category,
  });
  final String? nutrient, category;
  final bool least, perKcal;

  /// "protein"
  String get name =>
      core.sortChoices().most.firstWhere((x) => x.key == nutrient).name;

  Rank but({
    String? Function()? nutrient,
    bool? least,
    bool? perKcal,
    String? Function()? category,
  }) => Rank(
    nutrient: nutrient == null ? this.nutrient : nutrient(),
    least: least ?? this.least,
    perKcal: perKcal ?? this.perKcal,
    category: category == null ? this.category : category(),
  );

  @override
  bool operator ==(Object other) =>
      other is Rank &&
      nutrient == other.nutrient &&
      least == other.least &&
      perKcal == other.perKcal &&
      category == other.category;

  @override
  int get hashCode => Object.hash(nutrient, least, perKcal, category);
}

/// "Filtrera" for the ingredients. What is picked applies at once.
Future<void> openRank(
  BuildContext context,
  Rank rank,
  ValueChanged<Rank> onChanged,
) {
  final now = ValueNotifier(rank);
  void set(Rank r) {
    now.value = r;
    onChanged(r);
  }

  return showBeside<void>(
    context,
    title: context.l10n.filter,
    builder: (_) => ValueListenableBuilder(
      valueListenable: now,
      builder: (context, r, _) {
        final l = context.l10n;
        final nutrients = r.least
            ? core.sortChoices().least
            : core.sortChoices().most;
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Align(
              alignment: Alignment.centerLeft,
              child: Segmented<bool>(
                value: r.least,
                options: [(false, l.rankMost), (true, l.rankLeast)],
                // what one can have least of isn't all one can have most of
                onChanged: (v) => set(
                  r.but(
                    least: v,
                    nutrient: () =>
                        (v ? core.sortChoices().least : core.sortChoices().most)
                            .where((x) => x.key == r.nutrient)
                            .firstOrNull
                            ?.key,
                  ),
                ),
              ),
            ),
            const SizedBox(height: 14),
            Chips(
              children: [
                for (final x in nutrients)
                  Pick(
                    toBeginningOfSentenceCase(x.name),
                    on: x.key == r.nutrient,
                    onTap: () => set(
                      r.but(nutrient: () => x.key == r.nutrient ? null : x.key),
                    ),
                  ),
              ],
            ),
            if (r.nutrient != null) ...[
              if (r.nutrient != 'kcal') ...[
                Heading(l.rankEach),
                Align(
                  alignment: Alignment.centerLeft,
                  child: Segmented<bool>(
                    value: r.perKcal,
                    options: [(false, l.rankPer100g), (true, l.rankPer100kcal)],
                    onChanged: (v) => set(r.but(perKcal: v)),
                  ),
                ),
                if (r.perKcal)
                  Padding(
                    padding: const EdgeInsets.only(top: 8),
                    child: Text(l.rankPerKcalHelp, style: context.small),
                  ),
              ],
              Heading(l.rankCategory),
              Select<String?>(
                value: r.category,
                options: [
                  (null, l.rankAll),
                  for (final c in core.allCategories()) (c.key, c.name),
                ],
                onChanged: (v) => set(r.but(category: () => v)),
              ),
            ],
          ],
        );
      },
    ),
    actions: (context) => ValueListenableBuilder(
      valueListenable: now,
      builder: (context, r, _) => BesideActions(
        clear: r == const Rank() ? null : () => set(const Rank()),
        show: context.l10n.rankShow,
      ),
    ),
  );
}
