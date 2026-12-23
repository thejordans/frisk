import 'package:material_ui/material_ui.dart';

import '../log/log_sheet.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';
import '../products/products.dart';
import 'grocery_editor.dart';
import 'made_of_page.dart';
import 'pick_grocery.dart';
import 'values_page.dart';

Future<void> openGrocery(BuildContext context, String id) => Navigator.push(
  context,
  MaterialPageRoute(builder: (_) => GroceryPage(id: id)),
);

/// An ingredient: its values, what it weighs, its kinds and the recipes with it.
class GroceryPage extends StatefulWidget {
  const GroceryPage({super.key, required this.id});
  final String id;

  @override
  State<GroceryPage> createState() => _GroceryPageState();
}

class _GroceryPageState extends State<GroceryPage> {
  String get id => widget.id;

  /// As last shown: what the menu is about.
  GroceryView? _g;

  Future<GroceryView> _load() async {
    final g = await core.grocery(id: id);
    if (mounted) setState(() => _g = g);
    return g;
  }

  Future<void> _merge(GroceryView g) async {
    final l = context.l10n;
    final navigator = Navigator.of(context);
    final messenger = ScaffoldMessenger.of(context);
    final into = await pickGrocery(
      context,
      title: l.mergeWith(g.name.toLowerCase()),
      without: id,
    );
    if (into == null || !mounted) return;
    try {
      final target = await core.grocery(id: into);
      if (!mounted ||
          !await confirm(
            context,
            l.mergeInto(g.name.toLowerCase(), target.name.toLowerCase()),
            help: l.mergeIntoHelp(target.name.toLowerCase()),
            yes: l.mergeYes,
          )) {
        return;
      }
      await core.mergeGroceries(from: id, into: into);
    } catch (e) {
      say(messenger, problem(l, e));
      return;
    }
    // on to the one that is left, before anything asks for the one that is gone
    navigator.pushReplacement(
      MaterialPageRoute<void>(builder: (_) => GroceryPage(id: into)),
    );
    Changes.instance.bump();
  }

  Future<void> _delete(GroceryView g) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    final navigator = Navigator.of(context);
    if (g.uses > 0) {
      if (await confirm(
            context,
            l.groceryUsed(g.uses),
            help: l.groceryUsedHelp,
            yes: l.mergeWithOther,
          ) &&
          mounted) {
        await _merge(g);
      }
      return;
    }
    if (!await confirm(
      context,
      l.removeGrocery(g.name.toLowerCase()),
      help: l.removeGroceryHelp,
    )) {
      return;
    }
    try {
      await core.deleteGrocery(id: id);
    } catch (e) {
      say(messenger, problem(l, e));
      return;
    }
    navigator.pop();
    Changes.instance.bump();
    say(messenger, l.groceryRemoved(g.name));
  }

  Future<void> _zero() async {
    if (await confirm(
          context,
          context.l10n.countZero,
          help: context.l10n.countZeroHelp,
          yes: context.l10n.countZeroYes,
        ) &&
        mounted) {
      await change(context, () => core.countAsZero(id: id));
    }
  }

  Future<void> _clear() async {
    if (await confirm(
          context,
          context.l10n.clearValues,
          help: context.l10n.clearValuesHelp,
        ) &&
        mounted) {
      await change(context, () => core.clearValues(id: id));
    }
  }

  /// Everything that is seldom done to an ingredient.
  Widget _menu(GroceryView g) {
    final l = context.l10n;
    PopupMenuItem<void> item(String text, VoidCallback onTap) =>
        PopupMenuItem(onTap: onTap, child: Text(text));
    return PopupMenuButton<void>(
      itemBuilder: (_) => [
        item(l.valuesLmv, () => valuesFromLmv(context, id, g.name)),
        if (g.barcodes.isNotEmpty)
          item(
            l.valuesOff,
            () => offerProduct(context, id, g.offCode ?? g.barcodes.first),
          ),
        item(l.madeOfMenu, () => openMadeOf(context, id)),
        if (!g.ownValues || g.source != 'zero') item(l.countZeroMenu, _zero),
        if (g.ownValues) item(l.clearValuesMenu, _clear),
        const PopupMenuDivider(),
        item(l.mergeMenu, () => _merge(g)),
        item(l.remove, () => _delete(g)),
      ],
    );
  }

  /// Where the values come from, in words.
  String _source(L10n l, GroceryView g) => [
    if (g.inheritedFrom != null) l.inherited(g.inheritedFrom!),
    if (g.parts.isNotEmpty)
      l.fromIngredients
    else
      switch (g.source) {
        'lmv' when g.sourceName != null => l.fromLmv(g.sourceName!),
        'lmv' => l.srcLmv,
        'label' when g.sourceName != null => l.fromOff(g.sourceName!),
        'label' when g.inheritedFrom == null => l.srcLabel,
        'zero' => l.srcZero,
        null => l.noValues,
        _ => null,
      },
    if (g.byHand.isNotEmpty) l.changedByHand(g.byHand.join(', ').toLowerCase()),
    g.valuesNote,
  ].nonNulls.join('\n');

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
          if (_g != null) _menu(_g!),
        ],
      ),
      body: Loader<GroceryView>(
        load: _load,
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
            if (g.parent != null)
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton(
                  style: TextButton.styleFrom(padding: EdgeInsets.zero),
                  onPressed: () => openGrocery(context, g.parent!.id),
                  child: Text(
                    g.isKind
                        ? l.kindOf(g.parent!.title.toLowerCase())
                        : l.underOf(g.parent!.title.toLowerCase()),
                  ),
                ),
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
            Text(_source(l, g), style: context.small),
            if (g.byHand.isNotEmpty && (g.lmvId ?? g.offCode) != null)
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton(
                  onPressed: () => g.lmvId != null
                      ? offerLmv(context, id, g.lmvId!)
                      : offerProduct(context, id, g.offCode!),
                  child: Text(l.restoreValues),
                ),
              ),
            if (g.source == null)
              Padding(
                padding: const EdgeInsets.only(top: 10),
                child: Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: [
                    OutlinedButton(
                      onPressed: () => valuesFromLmv(context, id, g.name),
                      child: Text(l.valuesLmv),
                    ),
                    OutlinedButton(
                      onPressed: () => openMadeOf(context, id),
                      child: Text(l.madeOfMenu),
                    ),
                  ],
                ),
              ),
            NutritionTable(g.nutrition),
            if (g.parts.isNotEmpty) ...[
              Heading(l.madeOf),
              for (final p in g.parts)
                ListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                  title: Text(p.name),
                  subtitle: Text(p.amount, style: context.small),
                  trailing: p.kcal == null
                      ? null
                      : Text(l.kcalValue(n0(p.kcal!)), style: context.small),
                  onTap: p.groceryId == null
                      ? null
                      : () => openGrocery(context, p.groceryId!),
                ),
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton.icon(
                  onPressed: () => openMadeOf(context, id),
                  icon: const Icon(Icons.edit_outlined),
                  label: Text(l.changeEntry),
                ),
              ),
            ],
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
            if (g.under.isNotEmpty) ...[
              Heading(l.alsoUnder),
              Links(g.under, onTap: (id) => openGrocery(context, id)),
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
