import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../collections/collection_sheets.dart';
import '../files/deliver.dart';
import '../library/grocery_page.dart';
import '../library/tools_page.dart';
import '../lists/list_page.dart';
import '../log/line_sheet.dart';
import '../log/log_sheet.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';
import 'recipe_editor.dart';

/// `servings`: how many to show it for; null = as it is written. `why`: what made it
/// a suggestion.
Future<void> openRecipe(
  BuildContext context,
  String id, {
  double? servings,
  String? why,
}) => Navigator.push(
  context,
  MaterialPageRoute(
    builder: (_) => RecipePage(id: id, servings: servings, why: why),
  ),
);

class RecipePage extends StatefulWidget {
  const RecipePage({super.key, required this.id, this.servings, this.why});
  final String id;
  final String? why;
  final double? servings;

  @override
  State<RecipePage> createState() => _RecipePageState();
}

class _RecipePageState extends State<RecipePage> {
  /// Null: as the recipe is written.
  late double? _servings = widget.servings;

  /// Alternatives and kinds picked, for this visit.
  String? _picks;

  bool _sharing = false;

  /// Ingredients ticked off while cooking.
  final _ticked = <String>{};

  Future<void> _log() async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    final meal = await openAmount(
      context,
      day: today(),
      meal: core.mealAt(hour: DateTime.now().hour),
      kind: 'recipe',
      id: widget.id,
      picks: _picks,
    );
    if (meal != null) {
      say(messenger, l.logged(mealName(l, meal).toLowerCase()));
    }
  }

  /// The recipe in a file, for someone else with Frisk. `button`: where the share
  /// sheet points on an iPad.
  Future<void> _share(BuildContext button) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    setState(() => _sharing = true);
    try {
      final r = await core.recipe(id: widget.id);
      if (!button.mounted) return;
      final done = await deliver(
        button,
        core.shareName(title: r.title),
        (path) => core.shareRecipe(id: widget.id, path: path),
      );
      // on a phone the share sheet has said so itself
      if (done && !Platform.isIOS && !Platform.isAndroid) {
        say(messenger, l.sharedSaved);
      }
    } catch (e) {
      say(messenger, problem(l, e));
    } finally {
      if (mounted) setState(() => _sharing = false);
    }
  }

  Future<void> _edit() async {
    final id = await openRecipeEditor(context, widget.id);
    // deleted in the editor: nothing left to show
    if (!mounted) return;
    if (id == '') return Navigator.pop(context);
    // its lines may be others now
    if (id != null) setState(() => _picks = null);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(
        actions: [
          Builder(
            builder: (button) => IconButton(
              icon: Icon(Icons.adaptive.share),
              tooltip: l.shareRecipe,
              onPressed: _sharing ? null : () => _share(button),
            ),
          ),
          IconButton(
            icon: const Icon(Icons.edit_outlined),
            tooltip: l.edit,
            onPressed: _edit,
          ),
        ],
      ),
      body: Loader<RecipeView>(
        watch: (_servings, _picks),
        load: () =>
            core.recipe(id: widget.id, servings: _servings, picks: _picks),
        builder: (context, r) => LayoutBuilder(
          builder: (context, box) {
            final wide = box.maxWidth > 860;
            return PageList(
              maxWidth: wide ? 1040 : 640,
              children: [
                if (r.photos.isNotEmpty) _Photos(r.photos),
                const SizedBox(height: 16),
                if (widget.why != null)
                  Padding(
                    padding: const EdgeInsets.only(bottom: 8),
                    child: Row(
                      children: [
                        Icon(
                          Icons.auto_awesome_outlined,
                          size: 18,
                          color: context.frisk.copper,
                        ),
                        const SizedBox(width: 6),
                        Expanded(
                          child: Text(widget.why!, style: context.small),
                        ),
                      ],
                    ),
                  ),
                if (r.tags.isNotEmpty)
                  Text(
                    r.tags.join(' · '),
                    style: context.text.labelLarge!.copyWith(
                      color: context.colors.primary,
                    ),
                  ),
                Semantics(
                  header: true,
                  child: Text(r.title, style: context.text.headlineMedium),
                ),
                if (r.description.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 6),
                    child: Text(r.description),
                  ),
                const SizedBox(height: 8),
                Text(
                  [
                    if (r.minutes != null) l.minutes('${r.minutes}'),
                    ?r.yieldText,
                    if (r.kcal != null)
                      r.servings > 0
                          ? l.perPortion(n0(r.kcal!))
                          : l.kcalValue(n0(r.kcal!)),
                  ].join(' · '),
                  style: context.small,
                ),
                const SizedBox(height: 14),
                Wrap(
                  spacing: 10,
                  runSpacing: 10,
                  children: [
                    FilledButton.icon(
                      onPressed: _log,
                      icon: const Icon(Icons.local_fire_department_outlined),
                      label: Text(l.log),
                    ),
                    OutlinedButton.icon(
                      onPressed: () => addToList(
                        context,
                        (list) => core.addRecipeToList(
                          list: list,
                          recipe: r.id,
                          servings: r.servings,
                          picks: _picks,
                        ),
                      ),
                      icon: const Icon(Icons.shopping_cart_outlined),
                      label: Text(l.toList),
                    ),
                    OutlinedButton.icon(
                      onPressed: () => saveRecipeIn(
                        context,
                        recipe: r.id,
                        title: r.title,
                        servings: _servings,
                      ),
                      icon: Icon(
                        r.saved ? Icons.bookmark : Icons.bookmark_border,
                      ),
                      label: Text(r.saved ? l.isSaved : l.save),
                    ),
                  ],
                ),
                _Stars(r),
                if (wide)
                  Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Expanded(flex: 2, child: _ingredients(r)),
                      const SizedBox(width: 32),
                      Expanded(flex: 3, child: _method(r)),
                    ],
                  )
                else ...[
                  _ingredients(r),
                  _method(r),
                ],
              ],
            );
          },
        ),
      ),
    );
  }

  Widget _ingredients(RecipeView r) {
    final l = context.l10n;
    return Panel(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(l.ingredients, style: context.text.titleLarge),
          if (r.servings > 0)
            Row(
              children: [
                IconButton(
                  icon: const Icon(Icons.remove_circle_outline),
                  tooltip: l.less,
                  onPressed: r.servings <= r.step
                      ? null
                      : () => setState(() => _servings = r.servings - r.step),
                ),
                Text(
                  '${numText(r.servings)} ${r.servingsLabel}',
                  style: context.text.labelLarge,
                ),
                IconButton(
                  icon: const Icon(Icons.add_circle_outline),
                  tooltip: l.more,
                  onPressed: () =>
                      setState(() => _servings = r.servings + r.step),
                ),
              ],
            ),
          for (final s in r.ingredients) ...[
            if (s.name != null) Heading(s.name!),
            for (final x in s.lines) _line(x),
          ],
          if (r.tools.isNotEmpty) ...[
            Heading(l.tools),
            Links(r.tools, onTap: (id) => openTool(context, id)),
          ],
        ],
      ),
    );
  }

  Widget _line(IngredientLine x) {
    final l = context.l10n;
    final on = _ticked.contains(x.id);
    final faded = on || !x.used ? context.frisk.muted : null;
    return Row(
      children: [
        Expanded(
          child: MergeSemantics(
            child: InkWell(
              borderRadius: BorderRadius.circular(8),
              onTap: () =>
                  setState(() => on ? _ticked.remove(x.id) : _ticked.add(x.id)),
              child: Row(
                children: [
                  SizedBox(
                    width: x.alternative ? 56 : 36,
                    child: Align(
                      alignment: Alignment.centerRight,
                      child: Checkbox(
                        value: on,
                        visualDensity: VisualDensity.compact,
                        onChanged: (_) => setState(
                          () => on ? _ticked.remove(x.id) : _ticked.add(x.id),
                        ),
                      ),
                    ),
                  ),
                  const SizedBox(width: 6),
                  Expanded(
                    child: Text.rich(
                      TextSpan(
                        style: TextStyle(
                          color: faded,
                          decoration: on ? TextDecoration.lineThrough : null,
                        ),
                        children: [
                          if (x.alternative)
                            TextSpan(
                              text: '${l.alternative} ',
                              style: TextStyle(color: context.frisk.muted),
                            ),
                          if (x.amount.isNotEmpty)
                            TextSpan(
                              text: '${x.amount} ',
                              style: const TextStyle(
                                fontWeight: FontWeight.w700,
                              ),
                            ),
                          TextSpan(text: x.name),
                          if (x.kind != null)
                            TextSpan(
                              text: ' → ${x.kind}',
                              style: TextStyle(color: context.colors.primary),
                            ),
                          if (x.note != null)
                            TextSpan(
                              text: ' (${x.note})',
                              style: TextStyle(color: context.frisk.muted),
                            ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ),
        if (x.choices)
          IconButton(
            icon: const Icon(Icons.swap_horiz),
            color: context.colors.primary,
            tooltip: l.chooseFor(x.name),
            onPressed: () => openLine(
              context,
              made: (kind: 'recipe', id: widget.id),
              eaten: 1,
              picks: _picks,
              at: x.at,
              choosing: true,
              onPicks: (p) => setState(() => _picks = p),
            ),
          ),
        if (x.recipeId != null || x.groceryId != null)
          IconButton(
            icon: const Icon(Icons.chevron_right),
            color: context.frisk.muted,
            tooltip: x.name,
            onPressed: () => x.recipeId != null
                ? openRecipe(context, x.recipeId!)
                : openGrocery(context, x.groceryId!),
          ),
      ],
    );
  }

  Widget _method(RecipeView r) {
    final l = context.l10n;
    final strong = TextStyle(
      fontWeight: FontWeight.w700,
      color: context.colors.primary,
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (r.method.isNotEmpty) Heading(l.method),
        for (final s in r.method) ...[
          if (s.name != null) Heading(s.name!),
          for (final step in s.steps)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 8),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  SizedBox(
                    width: 34,
                    child: step.number == null
                        ? Icon(
                            Icons.lightbulb_outline,
                            size: 20,
                            color: context.frisk.copper,
                          )
                        : Text(
                            '${step.number}',
                            style: context.text.titleMedium!.copyWith(
                              color: context.colors.primary,
                            ),
                          ),
                  ),
                  Expanded(
                    child: Text.rich(
                      TextSpan(
                        style: context.text.bodyLarge!.copyWith(height: 1.45),
                        children: [
                          for (final p in step.parts)
                            TextSpan(
                              text: p.text,
                              style: p.reference ? strong : null,
                            ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
        ],
        if (r.nutrition.isNotEmpty) ...[
          Heading(
            r.servings > 0 ? '${l.nutrition} ${l.perServing}' : l.nutrition,
          ),
          if (r.richIn.isNotEmpty) Text(l.richIn(r.richIn.join(', '))),
          if (r.much.isNotEmpty) Text(l.muchOf(r.much.join(', '))),
          const SizedBox(height: 6),
          NutritionTable(r.nutrition),
          const SizedBox(height: 6),
          Text(
            l.countedLines('${r.counted}', '${r.countable}'),
            style: context.small,
          ),
        ],
        if (r.usedIn.isNotEmpty) ...[
          Heading(l.usedIn),
          Links(r.usedIn, onTap: (id) => openRecipe(context, id)),
        ],
      ],
    );
  }
}

/// Names to tap: recipes using something, kinds of an ingredient.
class Links extends StatelessWidget {
  const Links(this.links, {super.key, required this.onTap});
  final List<LinkView> links;
  final ValueChanged<String> onTap;

  @override
  Widget build(BuildContext context) => Wrap(
    spacing: 8,
    runSpacing: 4,
    children: [
      for (final x in links)
        ActionChip(label: Text(x.title), onPressed: () => onTap(x.id)),
    ],
  );
}

class _Photos extends StatelessWidget {
  const _Photos(this.photos);
  final List<PhotoView> photos;

  @override
  Widget build(BuildContext context) => SizedBox(
    height: 280,
    child: LayoutBuilder(
      builder: (context, box) {
        final w = photos.length == 1 ? box.maxWidth : box.maxWidth * 0.86;
        return ListView.separated(
          scrollDirection: Axis.horizontal,
          itemCount: photos.length,
          separatorBuilder: (_, _) => const SizedBox(width: 10),
          itemBuilder: (context, i) => SizedBox(
            width: w,
            child: ClipRRect(
              borderRadius: BorderRadius.circular(16),
              child: Photo(photos[i], pixels: 1400),
            ),
          ),
        );
      },
    ),
  );
}

class _Stars extends StatelessWidget {
  const _Stars(this.r);
  final RecipeView r;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 8),
      child: Row(
        children: [
          Text(l.yourRating, style: context.small),
          for (var i = 1; i <= 5; i++)
            IconButton(
              icon: Icon(i <= r.stars ? Icons.star : Icons.star_border),
              color: context.frisk.copper,
              visualDensity: VisualDensity.compact,
              tooltip: l.starsN('$i'),
              // the same star again takes the rating away
              onPressed: () => change(
                context,
                () => core.rateRecipe(id: r.id, stars: i == r.stars ? 0 : i),
              ),
            ),
        ],
      ),
    );
  }
}
