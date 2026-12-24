import 'package:material_ui/material_ui.dart';

import '../log/log_sheet.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';
import '../products/products.dart';
import 'grocery_editor.dart';
import 'library_page.dart';
import 'made_of_page.dart';
import 'manage.dart';
import 'pick_grocery.dart';
import 'values_page.dart';

Future<void> openGrocery(BuildContext context, String id) =>
    pushPage(context, (_) => GroceryPage(id: id));

/// An ingredient: its values, what it weighs, its kinds and the recipes with it.
class GroceryPage extends StatefulWidget {
  const GroceryPage({super.key, required this.id});
  final String id;

  @override
  State<GroceryPage> createState() => _GroceryPageState();
}

class _GroceryPageState extends State<GroceryPage> {
  String get id => widget.id;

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

  /// "Hantera": everything that is seldom done to an ingredient.
  void _manage(GroceryView g) {
    final l = context.l10n;
    void edit(GroceryPart part) => openGroceryEditor(context, id, part: part);
    openManage(
      context,
      g.name,
      [
        (Ic.edit, l.detailsMenu, () => edit(GroceryPart.details)),
        (Ic.link, l.mergeShort, () => _merge(g)),
        (Ic.flame, l.valuesMenu, () => edit(GroceryPart.nutrition)),
        if (g.barcodes.isNotEmpty)
          (
            Ic.barcode,
            l.valuesOff,
            () => offerProduct(context, id, g.offCode ?? g.barcodes.first),
          ),
        (Ic.barcode, l.addBarcode, () => addBarcode(context, id)),
        (Ic.scale, l.weightsMenu, () => edit(GroceryPart.weights)),
        (Ic.list, l.partsShort, () => openMadeOf(context, id)),
      ],
      remove: (l.removeIngredient, () => _delete(g)),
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
        (sheet) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(sheet.l10n.usualHelp, style: sheet.small),
            const SizedBox(height: 14),
            Chips(
              children: [
                for (final (kind, name) in [
                  (null, sheet.l10n.usualNone),
                  for (final k in g.kinds) (k.id, k.title),
                ])
                  Pick(
                    name,
                    on: kind == g.usual,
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
          ],
        ),
        title: context.l10n.usualTitle,
      );

  void _category(String key) {
    categoryWanted.value = key;
    Frame.instance.go(Part.library);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<GroceryView>(
      load: () => core.grocery(id: id),
      builder: (context, g) {
        final parent = g.parent;
        final low = g.name.toLowerCase();
        final log = PageAction(l.log, () => _log(context), icon: Ic.flame);
        return AppPage(
          part: Part.library,
          maxWidth: 720,
          back: parent?.title ?? l.navLibrary,
          onBack: () => parent == null
              ? _category(g.categoryKey)
              : Navigator.pushReplacement(
                  context,
                  MaterialPageRoute<void>(
                    builder: (_) => GroceryPage(id: parent.id),
                  ),
                ),
          tools: [PageTool(Ic.settings, l.manage, () => _manage(g))],
          wide: [
            if (g.source != null)
              FilledButton.icon(
                onPressed: log.onTap,
                icon: Icon(log.icon),
                label: Text(log.label),
              ),
            OutlinedButton.icon(
              onPressed: () => _manage(g),
              icon: const Icon(Ic.settings),
              label: Text(l.manage),
            ),
          ],
          floating: g.source == null ? null : log,
          head: [
            Wrap(
              spacing: 6,
              runSpacing: 6,
              children: [
                Tag(g.category, onTap: () => _category(g.categoryKey)),
                for (final a in g.above)
                  Tag(a.title, onTap: () => openGrocery(context, a.id)),
              ],
            ),
            const SizedBox(height: 8),
            PageTitle(g.name),
            const SizedBox(height: 4),
            Text(
              [
                ?g.brand,
                if (parent != null)
                  g.isKind
                      ? l.kindOf(parent.title.toLowerCase())
                      : l.underOf(parent.title.toLowerCase()),
                if (g.plural != null) l.manyName(g.plural!),
              ].join(' · '),
              style: context.muted,
            ),
            if (g.color != null || g.treat)
              Padding(
                padding: const EdgeInsets.only(top: 8),
                child: Wrap(
                  spacing: 8,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    if (g.color != null) ...[
                      ColorDots([g.color!], size: 12),
                      Text(plantColor(l, g.color!), style: context.small),
                    ],
                    if (g.treat) Mark(l.treat, treat: true),
                  ],
                ),
              ),
          ],
          children: [
            NutritionHead(l.per100g),
            if (_source(l, g).isNotEmpty)
              Align(
                alignment: Alignment.centerLeft,
                child: Tag(_source(l, g), soft: true, plain: true),
              ),
            if (g.byHand.isNotEmpty && (g.lmvId ?? g.offCode) != null)
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton(
                  style: TextButton.styleFrom(padding: EdgeInsets.zero),
                  onPressed: () => g.lmvId != null
                      ? offerLmv(context, id, g.lmvId!)
                      : offerProduct(context, id, g.offCode!),
                  child: Text(l.restoreValues),
                ),
              ),
            if (g.source == null)
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Chips(
                  children: [
                    OutlinedButton.icon(
                      onPressed: () => valuesFromLmv(context, id, g.name),
                      icon: const Icon(Ic.search),
                      label: Text(l.valuesLmv),
                    ),
                    OutlinedButton.icon(
                      onPressed: () => openMadeOf(context, id),
                      icon: const Icon(Ic.list),
                      label: Text(l.madeOfMenu),
                    ),
                  ],
                ),
              ),
            if (g.nutrition != null) ...[
              const SizedBox(height: 12),
              NutritionTable(g.nutrition!, per: l.per100g),
            ],
            const SizedBox(height: 28),
            const Divider(height: 1),
            Fold(
              size: FoldSize.large,
              title: l.weightsMenu,
              trailing: g.weights.isEmpty ? null : '${g.weights.length}',
              child: Text(
                g.weights.isEmpty ? l.weightsNone : g.weights.join('\n'),
              ),
            ),
            if (g.parts.isNotEmpty)
              Fold(
                size: FoldSize.large,
                title: l.madeOf,
                trailing: '${g.parts.length}',
                open: true,
                child: Column(
                  children: [
                    for (final p in g.parts)
                      PartRow(
                        p.name,
                        p.amount,
                        value: p.kcal == null ? null : l.kcalValue(n0(p.kcal!)),
                        onTap: p.groceryId == null
                            ? null
                            : () => openGrocery(context, p.groceryId!),
                      ),
                  ],
                ),
              ),
            if (g.barcodes.isNotEmpty)
              Fold(
                size: FoldSize.large,
                title: l.barcodes,
                trailing: g.barcodes.isEmpty ? null : '${g.barcodes.length}',
                child: Chips(
                  children: [
                    for (final code in g.barcodes)
                      InputChip(
                        avatar: const Icon(Ic.barcode, size: 16),
                        label: Text(code),
                        deleteIcon: const Icon(Ic.close, size: 15),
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
                      avatar: const Icon(Ic.plus, size: 16),
                      label: Text(l.addBarcode),
                      onPressed: () => addBarcode(context, g.id),
                    ),
                  ],
                ),
              ),
            if (g.kinds.isNotEmpty || g.under.isNotEmpty)
              Fold(
                size: FoldSize.large,
                title: l.underTitle(low),
                trailing: '${g.kinds.length + g.under.length}',
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 10,
                  children: [
                    if (g.kinds.isNotEmpty) ...[
                      Text(l.kinds, style: context.small),
                      _links(context, g.kinds),
                      TextButton.icon(
                        style: TextButton.styleFrom(padding: EdgeInsets.zero),
                        icon: const Icon(Ic.settings),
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
                    ],
                    if (g.under.isNotEmpty) ...[
                      if (g.kinds.isNotEmpty)
                        Text(l.alsoUnder, style: context.small),
                      _links(context, g.under),
                    ],
                  ],
                ),
              ),
            Fold(
              size: FoldSize.large,
              title: l.recipesWith(low),
              trailing: '${g.recipes.length}',
              child: g.recipes.isEmpty
                  ? Text(l.noRecipesYet, style: context.small)
                  : Column(
                      children: [
                        for (final r in g.recipes)
                          Hit(
                            title: r.title,
                            onTap: () => openRecipe(context, r.id),
                          ),
                      ],
                    ),
            ),
          ],
        );
      },
    );
  }

  Widget _links(BuildContext context, List<LinkView> to) => Chips(
    children: [
      for (final x in to)
        ActionChip(
          label: Text(x.title),
          onPressed: () => openGrocery(context, x.id),
        ),
    ],
  );
}
