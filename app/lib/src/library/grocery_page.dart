import 'package:material_ui/material_ui.dart';

import '../log/log_sheet.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';
import '../products/products.dart';
import 'grocery_editor.dart';

Future<void> openGrocery(BuildContext context, String id) => Navigator.push(
  context,
  MaterialPageRoute(builder: (_) => GroceryPage(id: id)),
);

/// An ingredient: its values, what it weighs, its kinds and the recipes with it.
class GroceryPage extends StatelessWidget {
  const GroceryPage({super.key, required this.id});
  final String id;

  Future<void> _log(BuildContext context) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    final meal = await openAmount(
      context,
      day: today(),
      meal: core.mealAt(hour: DateTime.now().hour),
      kind: 'grocery',
      id: id,
    );
    if (meal != null) {
      say(messenger, l.logged(mealName(l, meal).toLowerCase()));
    }
  }

  Future<void> _usual(BuildContext context, GroceryView g) =>
      showAppSheet<void>(
        context,
        (sheet) => SingleChildScrollView(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(sheet.l10n.usualTitle, style: sheet.text.titleLarge),
              Text(sheet.l10n.usualHelp, style: sheet.small),
              for (final (kind, name) in [
                (null, sheet.l10n.usualNone),
                for (final k in g.kinds) (k.id, k.title),
              ])
                ListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(name),
                  selected: kind == g.usual,
                  trailing: kind == g.usual ? const Icon(Icons.check) : null,
                  onTap: () async {
                    if (await change(
                          sheet,
                          () => core.setUsualKind(grocery: g.id, kind: kind),
                        ) &&
                        sheet.mounted) {
                      Navigator.pop(sheet);
                    }
                  },
                ),
            ],
          ),
        ),
      );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(
        actions: [
          IconButton(
            icon: const Icon(Icons.edit_outlined),
            tooltip: l.edit,
            onPressed: () => openGroceryEditor(context, id),
          ),
        ],
      ),
      body: Loader<GroceryView>(
        load: () => core.grocery(id: id),
        builder: (context, g) => PageList(
          maxWidth: 560,
          children: [
            Text(
              [?g.brand, g.path].join(' · '),
              style: context.text.labelLarge!.copyWith(
                color: context.colors.primary,
              ),
            ),
            Semantics(
              header: true,
              child: Text(g.name, style: context.text.headlineMedium),
            ),
            const SizedBox(height: 14),
            if (g.source != null)
              Align(
                alignment: Alignment.centerLeft,
                child: FilledButton.icon(
                  onPressed: () => _log(context),
                  icon: const Icon(Icons.local_fire_department_outlined),
                  label: Text(l.log),
                ),
              ),
            Heading('${l.nutrition} ${l.per100g}'),
            Text(switch (g.source) {
              _ when g.inheritedFrom != null => l.inherited(g.inheritedFrom!),
              'lmv' => l.srcLmv,
              'label' => l.srcLabel,
              'zero' => l.srcZero,
              _ => l.noValues,
            }, style: context.small),
            NutritionTable(g.nutrition),
            if (g.weights.isNotEmpty) ...[
              Heading(l.weights),
              Text(g.weights.join('\n')),
            ],
            Heading(l.barcodes),
            Wrap(
              spacing: 8,
              runSpacing: 4,
              children: [
                for (final code in g.barcodes)
                  InputChip(
                    label: Text(code),
                    deleteButtonTooltipMessage: l.remove,
                    onDeleted: () async {
                      if (await confirm(context, l.removeBarcode(code)) &&
                          context.mounted) {
                        await change(
                          context,
                          () => core.unlinkBarcode(code: code),
                        );
                      }
                    },
                  ),
                ActionChip(
                  avatar: const Icon(Icons.barcode_reader, size: 18),
                  label: Text(l.addBarcode),
                  onPressed: () => addBarcode(context, g.id),
                ),
              ],
            ),
            if (g.kinds.isNotEmpty) ...[
              Heading(l.kinds),
              Links(g.kinds, onTap: (id) => openGrocery(context, id)),
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton.icon(
                  icon: const Icon(Icons.tune),
                  label: Text(
                    l.usualKind(
                      g.kinds
                              .where((k) => k.id == g.usual)
                              .firstOrNull
                              ?.title ??
                          l.usualNone,
                    ),
                  ),
                  onPressed: () => _usual(context, g),
                ),
              ),
            ],
            if (g.recipes.isNotEmpty) ...[
              Heading(l.inRecipes),
              Links(g.recipes, onTap: (id) => openRecipe(context, id)),
            ],
          ],
        ),
      ),
    );
  }
}
