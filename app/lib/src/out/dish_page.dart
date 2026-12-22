import 'package:material_ui/material_ui.dart';

import '../library/grocery_page.dart';
import '../log/log_sheet.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';
import 'dish_editor.dart';

Future<void> openDish(BuildContext context, String id) => Navigator.push(
  context,
  MaterialPageRoute(builder: (_) => DishPage(id: id)),
);

/// A dish: where its numbers come from, its values and what is on the plate.
class DishPage extends StatelessWidget {
  const DishPage({super.key, required this.id});
  final String id;

  Future<void> _log(BuildContext context) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    final meal = await openAmount(
      context,
      day: today(),
      meal: core.mealAt(hour: DateTime.now().hour),
      kind: 'dish',
      id: id,
    );
    if (meal != null) {
      say(messenger, l.logged(mealName(l, meal).toLowerCase()));
    }
  }

  Future<void> _delete(BuildContext context) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    // leave first: this page must not try to show what is gone
    Navigator.pop(context);
    await core.deleteDish(id: id);
    Changes.instance.bump();
    say(
      messenger,
      l.dishRemoved,
      action: SnackBarAction(
        label: l.undo,
        onPressed: () async {
          await core.restoreDish(id: id);
          Changes.instance.bump();
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(
        actions: [
          IconButton(
            icon: const Icon(Icons.edit_outlined),
            tooltip: l.edit,
            onPressed: () => openDishEditor(context, id: id),
          ),
          PopupMenuButton<void>(
            itemBuilder: (_) => [
              PopupMenuItem(
                onTap: () => _delete(context),
                child: Text(l.remove),
              ),
            ],
          ),
        ],
      ),
      body: Loader<DishView>(
        load: () => core.dishView(id: id),
        builder: (context, d) => PageList(
          maxWidth: 640,
          children: [
            Text(
              d.place,
              style: context.text.labelLarge!.copyWith(
                color: context.colors.primary,
              ),
            ),
            Semantics(
              header: true,
              child: Text(d.name, style: context.text.headlineMedium),
            ),
            const SizedBox(height: 6),
            Text(
              [
                if (d.kcal != null) l.perPortion(n0(d.kcal!)),
                sourceName(l, d.source),
              ].join(' · '),
              style: context.small,
            ),
            const SizedBox(height: 14),
            Align(
              alignment: Alignment.centerLeft,
              child: FilledButton.icon(
                onPressed: () => _log(context),
                icon: const Icon(Icons.local_fire_department_outlined),
                label: Text(l.log),
              ),
            ),
            if (d.note.isNotEmpty) ...[
              const SizedBox(height: 14),
              SelectableText(d.note, style: context.small),
            ],
            if (d.parts.isNotEmpty) ...[
              Heading(l.onThePlate),
              for (final p in d.parts)
                ListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                  title: Text(p.name),
                  subtitle: Text(p.amount, style: context.small),
                  trailing: p.kcal == null
                      ? null
                      : Text(l.kcalValue(n0(p.kcal!)), style: context.small),
                  onTap: p.groceryId != null
                      ? () => openGrocery(context, p.groceryId!)
                      : p.recipeId != null
                      ? () => openRecipe(context, p.recipeId!)
                      : null,
                ),
              if (d.restaurantExtra)
                ListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                  title: Text(l.restaurantExtra),
                  subtitle: Text(l.restaurantExtraWhat, style: context.small),
                  trailing: Text(l.kcalValue('120'), style: context.small),
                ),
            ],
            Heading('${l.nutrition} ${l.perServing}'),
            NutritionTable(d.nutrition),
          ],
        ),
      ),
    );
  }
}
