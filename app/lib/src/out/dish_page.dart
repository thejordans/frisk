import 'package:material_ui/material_ui.dart';

import '../library/grocery_page.dart';
import '../library/manage.dart';
import '../log/log_sheet.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';
import 'dish_editor.dart';
import 'out_page.dart';

Future<void> openDish(BuildContext context, String id) =>
    pushPage(context, (_) => DishPage(id: id));

/// A dish: where its numbers come from, its values and what is on the plate.
class DishPage extends StatelessWidget {
  const DishPage({super.key, required this.id});
  final String id;

  /// To its place, among the others.
  void _toPlace(String id) {
    placeWanted.value = id;
    Frame.instance.goFood(Food.out);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<DishView>(
      load: () => core.dishView(id: id),
      builder: (context, d) {
        return AppPage(
          part: Part.food,
          food: Food.out,
          maxWidth: 720,
          back: d.place,
          onBack: () => _toPlace(d.placeId),
          tools: [
            PageTool(Ic.edit, l.edit, () => openDishEditor(context, id: id)),
            PageTool.more(l.moreToDo, [
              Cmd(
                Ic.trash,
                l.removeDishLong,
                () => takeAway(context, 'dish', id, l.dishRemoved, leave: true),
                danger: true,
              ),
            ]),
          ],
          action: PageAction(
            l.log,
            () => logThis(context, 'dish', id),
            icon: Ic.flame,
          ),
          head: [
            Wrap(
              spacing: 6,
              runSpacing: 6,
              children: [
                Tag(l.eatOut, onTap: () => Frame.instance.goFood(Food.out)),
                Tag(d.place, onTap: () => _toPlace(d.placeId)),
              ],
            ),
            const SizedBox(height: 8),
            PageTitle(d.name),
            const SizedBox(height: 4),
            SelectableText(
              [
                sourceName(l, d.source),
                if (d.note.isNotEmpty) d.note,
              ].join(' · '),
              style: context.muted,
            ),
          ],
          children: [
            if (d.parts.isNotEmpty) ...[
              Heading(l.onThePlate),
              for (final p in d.parts)
                PartRow(
                  p.name,
                  p.amount,
                  value: p.kcal == null ? null : l.kcalValue(n0(p.kcal!)),
                  onTap: p.groceryId != null
                      ? () => openGrocery(context, p.groceryId!)
                      : p.recipeId != null
                      ? () => openRecipe(context, p.recipeId!)
                      : null,
                ),
              if (d.restaurantExtra)
                PartRow(
                  l.restaurantExtra,
                  l.restaurantExtraWhat,
                  value: l.kcalValue('120'),
                ),
            ],
            NutritionHead(l.perServing),
            if (d.nutrition == null)
              Text(l.noValues, style: context.small)
            else ...[
              NutritionTable(d.nutrition!, per: l.perServing),
            ],
          ],
        );
      },
    );
  }
}
