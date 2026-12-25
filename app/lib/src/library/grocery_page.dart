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

  /// How many of the recipes show, until all are asked for.
  static const _few = 5;
  bool _all = false;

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
    await takeAway(
      context,
      'grocery',
      id,
      l.groceryRemoved(g.name),
      leave: true,
    );
  }

  /// What is seldom done to an ingredient.
  List<Cmd> _more(L10n l, GroceryView g) => [
    Cmd(Ic.barcode, l.addBarcode, () => addBarcode(context, id)),
    if (g.barcodes.isNotEmpty)
      Cmd(
        Ic.flame,
        l.valuesOff,
        () => offerProduct(context, id, g.offCode ?? g.barcodes.first),
      ),
    Cmd(Ic.link, l.mergeShort, () => _merge(g)),
    Cmd(Ic.trash, l.removeIngredient, () => _delete(g), danger: true),
  ];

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
    Frame.instance.goFood(Food.groceries);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<GroceryView>(
      load: () => core.grocery(id: id),
      builder: (context, g) {
        final parent = g.parent;
        final low = g.name.toLowerCase();
        void edit() => openGroceryEditor(context, id);
        return AppPage(
          part: Part.food,
          food: Food.groceries,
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
          tools: [
            PageTool(Ic.edit, l.edit, edit),
            PageTool.more(l.moreToDo, _more(l, g)),
          ],
          action: g.source == null
              ? null
              : PageAction(
                  l.log,
                  () => logThis(context, 'grocery', id),
                  icon: Ic.flame,
                ),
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
                      onPressed: edit,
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
            Heading(l.weightsMenu),
            Text(g.weights.isEmpty ? l.weightsNone : g.weights.join('\n')),
            if (g.parts.isNotEmpty) ...[
              Heading(l.madeOf),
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
            if (g.barcodes.isNotEmpty) ...[
              Heading(l.barcodes),
              Chips(
                children: [
                  for (final code in g.barcodes)
                    InputChip(
                      avatar: const Icon(Ic.barcode, size: 16),
                      label: Text(code),
                      deleteIcon: const Icon(Ic.close, size: 15),
                      deleteButtonTooltipMessage: l.remove,
                      onDeleted: () =>
                          takeAway(context, 'barcode', code, l.barcodeRemoved),
                    ),
                ],
              ),
            ],
            if (g.kinds.isNotEmpty || g.under.isNotEmpty) ...[
              Heading(l.underTitle(low)),
              if (g.kinds.isNotEmpty) ...[
                Text(l.kinds, style: context.small),
                const SizedBox(height: 8),
                _links(context, g.kinds),
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton.icon(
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
                ),
              ],
              if (g.under.isNotEmpty) ...[
                if (g.kinds.isNotEmpty) ...[
                  Text(l.alsoUnder, style: context.small),
                  const SizedBox(height: 8),
                ],
                _links(context, g.under),
              ],
            ],
            Heading(l.recipesWith(low)),
            if (g.recipes.isEmpty)
              Text(l.noRecipesYet, style: context.small)
            else ...[
              for (final r in _all ? g.recipes : g.recipes.take(_few))
                Hit(
                  title: r.title,
                  goes: true,
                  onTap: () => openRecipe(context, r.id),
                ),
              if (g.recipes.length > _few && !_all)
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton(
                    style: TextButton.styleFrom(padding: EdgeInsets.zero),
                    onPressed: () => setState(() => _all = true),
                    child: Text(l.showAllN('${g.recipes.length}')),
                  ),
                ),
            ],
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
