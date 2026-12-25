import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'part_sheet.dart';
import 'pick_grocery.dart';

/// What something is made of, the same for an ingredient made of others and a dish eaten
/// out: a row for each, tapped to change how much, and a way to add one.
class PartsEditor extends StatelessWidget {
  const PartsEditor({
    super.key,
    required this.parts,
    required this.counts,
    required this.onChanged,
    this.recipes = false,
  });
  final List<PartDraft> parts;

  /// What each gives. While they are counted again there may be fewer than parts.
  final List<PartCount> counts;
  final ValueChanged<List<PartDraft>> onChanged;

  /// One of our recipes can be a part too.
  final bool recipes;

  Future<void> _add(BuildContext context, {bool recipe = false}) async {
    final l = context.l10n;
    final id = recipe
        ? await pickRecipe(context, title: l.addRecipe)
        : await pickGrocery(context, title: l.addIngredient);
    if (id == null || !context.mounted) return;
    final p = await core.partDraft(
      grocery: recipe ? null : id,
      recipe: recipe ? id : null,
    );
    if (!context.mounted) return;
    final done = await editPart(context, p, adding: true);
    if (done?.part != null) onChanged([...parts, done!.part!]);
  }

  Future<void> _open(BuildContext context, int i) async {
    final done = await editPart(context, parts[i]);
    if (done == null) return;
    onChanged([...parts.take(i), ?done.part, ...parts.skip(i + 1)]);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, p) in parts.indexed)
          PartTile(
            p,
            counts.elementAtOrNull(i),
            onTap: () => _open(context, i),
          ),
        Hit(
          icon: Ic.plus,
          accent: true,
          title: l.addIngredient,
          onTap: () => _add(context),
        ),
        if (recipes)
          Hit(
            icon: Ic.plus,
            accent: true,
            title: l.addRecipe,
            onTap: () => _add(context, recipe: true),
          ),
      ],
    );
  }
}

/// What the parts give together.
class PartsTotal extends StatelessWidget {
  const PartsTotal(
    this.kcal, {
    super.key,
    required this.protein,
    required this.fat,
    required this.carbs,
    this.missing,
  });

  /// "125 kcal/100 g"; none: it can't be counted yet, and `missing` says why.
  final String? kcal, missing;
  final double protein, fat, carbs;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          liveRegion: true,
          child: Text(
            kcal ?? '–',
            style: context.text.titleSmall!.copyWith(fontSize: 19),
          ),
        ),
        Text(
          kcal == null && missing != null
              ? missing!
              : '${l.protein} ${n0(protein)} g · ${l.fat} ${n0(fat)} g · ${l.carbs} ${n0(carbs)} g',
          style: context.small,
        ),
      ],
    );
  }
}
