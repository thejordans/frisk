import 'dart:io';
import 'dart:math' as math;

import 'package:flutter/rendering.dart' show RenderFlex;
import 'package:material_ui/material_ui.dart';
import 'package:wakelock_plus/wakelock_plus.dart';

import '../collections/collection_sheets.dart';
import '../files/deliver.dart';
import '../library/grocery_page.dart';
import '../library/tools_page.dart';
import '../lists/list_page.dart';
import '../log/log_sheet.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/nutrition_table.dart';
import '../ui/widgets.dart';
import 'recipe_card.dart';
import 'recipe_editor.dart';
import 'recipes_page.dart';

/// `servings`: how many to show it for; null = as it is written. `why`: what made it
/// a suggestion. `from`: the recipe it is used in.
Future<void> openRecipe(
  BuildContext context,
  String id, {
  double? servings,
  String? why,
  String? from,
}) => pushPage(
  context,
  (_) => RecipePage(id: id, servings: servings, why: why, from: from),
);

class RecipePage extends StatefulWidget {
  const RecipePage({
    super.key,
    required this.id,
    this.servings,
    this.why,
    this.from,
  });
  final String id;
  final String? why, from;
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
  bool _awake = false;

  /// The ingredients beside the page, on a phone.
  bool _panel = false;

  /// Ingredients ticked off while cooking.
  final _ticked = <String>{};

  /// Recipes used here, folded out: by the line, and by the step and its place.
  final _open = <String>{};

  final _nutrition = GlobalKey();

  @override
  void initState() {
    super.initState();
    Roll.smart.addListener(_changed);
    Roll.read();
  }

  void _changed() => setState(() {});

  @override
  void dispose() {
    Roll.smart.removeListener(_changed);
    if (_awake) WakelockPlus.disable();
    super.dispose();
  }

  Future<void> _wake() async {
    setState(() => _awake = !_awake);
    try {
      await WakelockPlus.toggle(enable: _awake);
    } catch (_) {
      // a computer that can't: the button goes back
      if (mounted) setState(() => _awake = false);
    }
  }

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

  /// The recipe in a file, for someone else with Frisk.
  Future<void> _share() async {
    if (_sharing) return;
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    setState(() => _sharing = true);
    try {
      final r = await core.recipe(id: widget.id);
      if (!mounted) return;
      final done = await deliver(
        context,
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

  void _tick(String line) => setState(
    () => _ticked.contains(line) ? _ticked.remove(line) : _ticked.add(line),
  );

  void _fold(String key) =>
      setState(() => _open.contains(key) ? _open.remove(key) : _open.add(key));

  Future<void> _use(IngredientLine x, String key) async {
    final p = await core.pickLine(
      kind: 'recipe',
      id: widget.id,
      picks: _picks,
      at: x.at,
      key: key,
    );
    if (mounted) setState(() => _picks = p);
  }

  Future<void> _kinds(IngredientLine x) async {
    final d = await core.lineDraft(
      kind: 'recipe',
      id: widget.id,
      eaten: 1,
      picks: _picks,
      at: x.at,
    );
    if (!mounted) return;
    final key = await showAppSheet<String>(
      context,
      (_) => _KindSheet(d.kinds, grocery: x.groceryId!),
      title: context.l10n.whichKind(x.name.toLowerCase()),
    );
    if (key != null) await _use(x, key);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<RecipeView>(
      watch: (_servings, _picks),
      load: () =>
          core.recipe(id: widget.id, servings: _servings, picks: _picks),
      builder: (context, r) => LayoutBuilder(
        builder: (context, box) {
          final wide = box.maxWidth > 860;
          final panel = !wide && r.ingredients.isNotEmpty;
          return AppPage(
            part: Part.recipes,
            back: widget.from == null ? l.allRecipes : l.backTo(widget.from!),
            maxWidth: 1240,
            tools: [
              Roll.tool(context),
              PageTool(Ic.share, l.shareRecipe, _share, quiet: true),
              PageTool(Ic.edit, l.edit, _edit),
            ],
            wide: [
              IconButton(
                icon: const Icon(Ic.share),
                tooltip: l.shareRecipe,
                onPressed: _share,
              ),
              OutlinedButton.icon(
                onPressed: _edit,
                icon: const Icon(Ic.edit),
                label: Text(l.edit),
              ),
            ],
            floating: panel
                ? PageAction(
                    l.ingredients,
                    () => setState(() => _panel = !_panel),
                    icon: _panel ? Ic.close : Ic.list,
                  )
                : null,
            covered: panel && _panel,
            over: panel
                ? _Panel(
                    open: _panel,
                    onClose: () => setState(() => _panel = false),
                    child: _ingredients(r, scroll: true),
                  )
                : null,
            children: wide
                ? [
                    Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        if (r.photos.isNotEmpty) ...[
                          Expanded(flex: 5, child: _Photos(r.photos)),
                          const SizedBox(width: 28),
                        ],
                        Expanded(flex: 4, child: _head(r)),
                      ],
                    ),
                    const SizedBox(height: 36),
                    Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        SizedBox(
                          width: math.min(380, box.maxWidth * 0.34),
                          child: _Sticky(
                            child: Panel(
                              padding: const EdgeInsets.symmetric(
                                horizontal: 24,
                                vertical: 22,
                              ),
                              child: _ingredients(r),
                            ),
                          ),
                        ),
                        const SizedBox(width: 48),
                        Expanded(child: _method(r)),
                      ],
                    ),
                  ]
                : [
                    if (r.photos.isNotEmpty) ...[
                      _Photos(r.photos),
                      const SizedBox(height: 18),
                    ],
                    _head(r),
                    const SizedBox(height: 26),
                    _method(r),
                  ],
          );
        },
      ),
    );
  }

  Widget _head(RecipeView r) {
    final l = context.l10n;
    final narrow = context.narrow;
    Widget fact(IconData icon, String text, {VoidCallback? onTap}) => InkWell(
      onTap: onTap,
      child: Row(
        mainAxisSize: MainAxisSize.min,
        spacing: 8,
        children: [
          Icon(icon, color: context.colors.primary),
          Flexible(
            child: Text(
              text,
              style: context.text.bodyMedium!.copyWith(
                fontWeight: FontWeight.w600,
              ),
            ),
          ),
        ],
      ),
    );
    void toNutrition() {
      final c = _nutrition.currentContext;
      if (c != null) {
        Scrollable.ensureVisible(
          c,
          duration: const Duration(milliseconds: 300),
          curve: Curves.easeOut,
        );
      }
    }

    final b = r.brings;
    final facts = [
      if (r.minutes != null) fact(Ic.clock, l.minutes('${r.minutes}')),
      if (r.yieldText != null) fact(Ic.yield, r.yieldText!),
      if (r.points != null)
        fact(Ic.flame, l.pointsPer(n0(r.points!)), onTap: toNutrition),
      if (r.kcal != null)
        fact(
          Ic.flame,
          r.servings > 0 ? l.kcalPer(n0(r.kcal!)) : l.kcalValue(n0(r.kcal!)),
          onTap: toNutrition,
        ),
      if (b != null && (b.greens > 0 || b.plants > 0))
        Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 10,
          children: [
            if (b.colors.isNotEmpty) ColorDots(b.colors, size: 11),
            Flexible(
              child: Text(
                '${[if (b.greens > 0) l.bringsGreens(n0(b.greens)), if (b.plants > 0) l.bringsPlants(b.plants)].join(' · ')} ${l.perServingShort}',
                style: context.text.bodyMedium!.copyWith(
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
          ],
        ),
      if (r.treat) Mark(l.treat, treat: true),
      if (r.alcohol != null)
        fact(
          Ic.glass,
          r.alcohol! < 0.5
              ? l.alcoholFree
              : l.alcoholIn(n0(r.alcohol!), numText(r.alcohol! / 12)),
        ),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (r.tags.isNotEmpty)
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [
              for (final t in r.tags) Tag(t, onTap: () => showRecipesTagged(t)),
            ],
          ),
        if (widget.why != null) Notice(widget.why!),
        const SizedBox(height: 8),
        Semantics(
          header: true,
          child: Text(
            r.title,
            style: context.text.headlineLarge!.copyWith(
              fontSize: narrow ? 30 : 42,
            ),
          ),
        ),
        if (r.description.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 8),
            child: Text(
              r.description,
              style: context.muted.copyWith(fontSize: 18),
            ),
          ),
        const SizedBox(height: 12),
        if (r.stars > 0)
          StarRow(r.stars.toDouble())
        else
          Text(l.noRatingYet, style: context.muted),
        const SizedBox(height: 14),
        if (facts.isNotEmpty) ...[
          const Divider(),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 14),
            child: Wrap(spacing: 22, runSpacing: 12, children: facts),
          ),
          const Divider(),
          const SizedBox(height: 16),
        ],
        if (r.usedIn.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(bottom: 14),
            child: Wrap(
              crossAxisAlignment: WrapCrossAlignment.center,
              children: [
                Text('${l.usedInShort}: ', style: context.muted),
                for (final x in r.usedIn)
                  TextButton(
                    onPressed: () => openRecipe(context, x.id),
                    child: Text(x.title),
                  ),
              ],
            ),
          ),
        Wrap(
          spacing: 10,
          runSpacing: 10,
          children: [
            OutlinedButton.icon(
              onPressed: () => saveRecipeIn(
                context,
                recipe: r.id,
                title: r.title,
                servings: _servings,
              ),
              icon: Icon(r.saved ? Ic.bookmarkFill : Ic.bookmark),
              label: Text(r.saved ? l.isSaved : l.save),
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
                name: r.title,
              ),
              icon: const Icon(Ic.cart),
              label: Text(l.addToListLong),
            ),
            OutlinedButton.icon(
              onPressed: _log,
              icon: const Icon(Ic.flame),
              label: Text(l.log),
            ),
            OutlinedButton.icon(
              onPressed: _wake,
              icon: const Icon(Ic.sun),
              style: !_awake
                  ? null
                  : OutlinedButton.styleFrom(
                      backgroundColor: context.colors.primaryContainer,
                      foregroundColor: context.colors.primary,
                      iconColor: context.colors.primary,
                      side: BorderSide(
                        color: context.colors.primary,
                        width: 1.5,
                      ),
                    ),
              label: Text(_awake ? l.isAwake : l.keepAwake),
            ),
          ],
        ),
        const SizedBox(height: 14),
        _Rate(r),
      ],
    );
  }

  /// `scroll`: in the panel, where the list scrolls under its head.
  Widget _ingredients(RecipeView r, {bool scroll = false}) {
    final l = context.l10n;
    final list = [
      for (final (i, s) in r.ingredients.indexed) ...[
        if (s.name != null)
          Padding(
            padding: const EdgeInsets.only(top: 20, bottom: 6),
            child: Kicker(s.name!),
          )
        else if (i > 0)
          const Padding(
            padding: EdgeInsets.only(top: 18, bottom: 6),
            child: Divider(thickness: 2),
          ),
        for (final (k, x) in s.lines.indexed)
          _line(
            r,
            x,
            last: k == s.lines.length - 1 || s.lines[k + 1].alternative,
          ),
      ],
      if (r.tools.isNotEmpty) ...[
        Padding(
          padding: const EdgeInsets.only(top: 20, bottom: 6),
          child: Kicker(l.tools),
        ),
        for (final t in r.tools)
          Align(
            alignment: Alignment.centerLeft,
            child: TextButton(
              style: TextButton.styleFrom(padding: EdgeInsets.zero),
              onPressed: () => openTool(context, t.id),
              child: Text(t.title),
            ),
          ),
      ],
    ];
    return Column(
      mainAxisSize: scroll ? MainAxisSize.max : MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: EdgeInsets.only(right: scroll ? 44 : 0, bottom: 8),
          child: Wrap(
            alignment: WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            spacing: 12,
            runSpacing: 8,
            children: [
              Text(l.ingredients, style: context.text.headlineSmall),
              if (r.servings > 0)
                Counter(
                  value: numText(r.servings),
                  label: r.servingsLabel,
                  onLess: r.servings <= r.step
                      ? null
                      : () => setState(() => _servings = r.servings - r.step),
                  onMore: () => setState(() => _servings = r.servings + r.step),
                ),
            ],
          ),
        ),
        if (scroll)
          Expanded(
            child: ListView(
              padding: const EdgeInsets.only(bottom: 90),
              children: list,
            ),
          )
        else
          ...list,
      ],
    );
  }

  Widget _line(RecipeView r, IngredientLine x, {required bool last}) {
    final l = context.l10n;
    final on = _ticked.contains(x.id);
    final style = context.text.bodyMedium!;
    final strong = style.copyWith(fontWeight: FontWeight.w800);
    final muted = TextStyle(color: context.frisk.muted, fontSize: 14);
    final text = Text.rich(
      TextSpan(
        style: TextStyle(decoration: on ? TextDecoration.lineThrough : null),
        children: [
          if (x.alternative)
            TextSpan(
              text: '${l.alternative} ',
              style: muted.copyWith(fontStyle: FontStyle.italic),
            ),
          if (x.amount.isNotEmpty)
            TextSpan(text: '${x.amount} ', style: strong),
          if (x.recipeId != null)
            TextSpan(
              text: x.name,
              style: TextStyle(
                color: context.colors.primary,
                fontWeight: FontWeight.w700,
              ),
            )
          else
            TextSpan(text: x.kind?.toLowerCase() ?? x.name),
          if (x.note != null) TextSpan(text: ' (${x.note})', style: muted),
        ],
      ),
    );
    final open = _open.contains(x.id);
    return Container(
      decoration: last
          ? null
          : BoxDecoration(
              border: Border(bottom: BorderSide(color: context.frisk.line)),
            ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Row(
            children: [
              Expanded(
                child: MergeSemantics(
                  child: InkWell(
                    borderRadius: BorderRadius.circular(8),
                    onTap: () => _tick(x.id),
                    child: Opacity(
                      opacity: on
                          ? 0.45
                          : x.used
                          ? 1
                          : 0.55,
                      child: Padding(
                        padding: EdgeInsets.only(
                          left: x.alternative ? 18 : 0,
                          top: 9,
                          bottom: 9,
                        ),
                        child: Row(
                          children: [
                            IgnorePointer(
                              child: SizedBox.square(
                                dimension: 22,
                                child: Checkbox(value: on, onChanged: (_) {}),
                              ),
                            ),
                            const SizedBox(width: 12),
                            Expanded(child: text),
                            if (x.kcal != null)
                              Padding(
                                padding: const EdgeInsets.only(left: 8),
                                child: Text(
                                  l.kcalValue(n0(x.kcal!)),
                                  style: context.small,
                                ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
              if (x.pick != null)
                OutlinedButton(
                  style: OutlinedButton.styleFrom(
                    foregroundColor: context.colors.primary,
                    backgroundColor: Colors.transparent,
                    textStyle: context.text.labelMedium!.copyWith(fontSize: 13),
                    padding: const EdgeInsets.symmetric(horizontal: 10),
                    minimumSize: const Size(0, 34),
                  ),
                  onPressed: () => _use(x, x.pick!),
                  child: Text(
                    x.delta.isEmpty ? l.useThis : '${l.useThis}  ${x.delta}',
                  ),
                ),
              if (x.kinds && x.used)
                IconButton(
                  icon: const Icon(Ic.chevronDown, size: 18),
                  color: context.colors.primary,
                  tooltip: '${l.pickKind}: ${x.name}',
                  constraints: const BoxConstraints.tightFor(
                    width: 38,
                    height: 38,
                  ),
                  padding: EdgeInsets.zero,
                  onPressed: () => _kinds(x),
                ),
              if (x.recipeId != null)
                IconButton(
                  icon: const Icon(Ic.chevronRight, size: 18),
                  color: context.frisk.muted,
                  tooltip: '${l.subOpen}: ${x.name}',
                  onPressed: () => openRecipe(
                    context,
                    x.recipeId!,
                    from: r.title,
                    servings: r.subMethods
                        .where((m) => m.id == x.recipeId)
                        .firstOrNull
                        ?.servings,
                  ),
                ),
            ],
          ),
          if (x.sub.isNotEmpty) ...[
            Align(
              alignment: Alignment.centerLeft,
              child: Padding(
                padding: const EdgeInsets.only(left: 30, bottom: 6),
                child: TextButton.icon(
                  style: TextButton.styleFrom(
                    minimumSize: const Size(0, 32),
                    padding: const EdgeInsets.symmetric(horizontal: 4),
                    iconSize: 16,
                    textStyle: context.text.labelMedium!.copyWith(fontSize: 13),
                  ),
                  onPressed: () => _fold(x.id),
                  icon: Icon(open ? Ic.chevronUp : Ic.chevronDown),
                  label: Text(open ? l.subHide : l.subShow),
                ),
              ),
            ),
            if (open)
              Container(
                margin: const EdgeInsets.only(left: 30, bottom: 10),
                padding: const EdgeInsets.only(left: 12),
                decoration: BoxDecoration(
                  border: Border(
                    left: BorderSide(
                      width: 2,
                      color: context.colors.primaryContainer,
                    ),
                  ),
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    for (final y in x.sub)
                      Padding(
                        padding: EdgeInsets.only(
                          left: y.alternative ? 18 : 0,
                          top: 4,
                          bottom: 4,
                        ),
                        child: Text.rich(
                          TextSpan(
                            style: const TextStyle(fontSize: 15),
                            children: [
                              if (y.alternative)
                                TextSpan(
                                  text: '${l.alternative} ',
                                  style: muted,
                                ),
                              if (y.amount.isNotEmpty)
                                TextSpan(
                                  text: '${y.amount} ',
                                  style: const TextStyle(
                                    fontWeight: FontWeight.w800,
                                  ),
                                ),
                              TextSpan(text: y.name),
                              if (y.note != null)
                                TextSpan(text: ' (${y.note})', style: muted),
                            ],
                          ),
                        ),
                      ),
                  ],
                ),
              ),
          ],
        ],
      ),
    );
  }

  Widget _method(RecipeView r) {
    final l = context.l10n;
    final n = r.nutrition;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: Text(l.method, style: context.text.headlineSmall),
        ),
        // how to make what is used in it, unless a step says when
        for (final m in r.subMethods)
          if (!m.inSteps)
            Container(
              margin: const EdgeInsets.only(top: 12),
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 4),
              decoration: BoxDecoration(
                borderRadius: radius,
                border: Border.all(color: context.frisk.line),
              ),
              child: Fold(
                title: l.subMethod(m.title.toLowerCase()),
                child: _sub(r, m),
              ),
            ),
        if (r.method.isEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 10),
            child: Text(l.noSteps, style: context.muted),
          ),
        for (final (i, s) in r.method.indexed) ...[
          if (s.name != null)
            Padding(
              padding: const EdgeInsets.only(top: 22),
              child: Kicker(s.name!),
            ),
          for (final (k, step) in s.steps.indexed) _step(r, step, '$i-$k'),
        ],
        if (n != null) ...[
          const SizedBox(height: 32),
          const Divider(),
          const SizedBox(height: 18),
          Text.rich(
            key: _nutrition,
            TextSpan(
              text: l.nutritionPer,
              style: context.text.headlineSmall,
              children: [
                if (r.servings > 0)
                  TextSpan(
                    text: ' ${l.perServing}',
                    style: context.small.copyWith(fontWeight: FontWeight.w700),
                  ),
              ],
            ),
          ),
          const SizedBox(height: 12),
          NutritionTable(n, per: r.servings > 0 ? l.perServing : ''),
          const SizedBox(height: 12),
          for (final t in [
            if (r.totalKcal != null && r.yieldText != null)
              l.wholeRecipe(r.yieldText!, n0(r.totalKcal!)),
            l.countedOf('${r.counted}', '${r.countable}'),
          ])
            Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: Text(t, style: context.small),
            ),
          if (r.missing.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: Notice(
                l.notCountedList(
                  r.missing
                      .map(
                        (m) => m.values
                            ? l.lacksValues(m.name)
                            : l.lacksWeight(m.name),
                      )
                      .join(', '),
                ),
                action: Wrap(
                  children: [
                    for (final m in r.missing)
                      if (m.groceryId != null)
                        TextButton(
                          onPressed: () => openGrocery(context, m.groceryId!),
                          child: Text(m.name),
                        ),
                  ],
                ),
              ),
            ),
          if (r.swapped.isNotEmpty)
            Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: Text(
                l.countedWith(r.swapped.join(', ')),
                style: context.small,
              ),
            ),
          Text(l.countedHow, style: context.small),
        ],
      ],
    );
  }

  Widget _step(RecipeView r, MethodStep step, String key) {
    final size = step.number == null ? 16.0 : 17.0;
    final ref = TextStyle(
      fontWeight: FontWeight.w700,
      color: context.colors.primary,
    );
    final opened = <SubMethod>[];
    final text = Text.rich(
      TextSpan(
        style: context.text.bodyLarge!.copyWith(fontSize: size),
        children: [
          for (final (i, p) in step.parts.indexed)
            if (p.recipeId != null)
              WidgetSpan(
                alignment: PlaceholderAlignment.baseline,
                baseline: TextBaseline.alphabetic,
                child: Builder(
                  builder: (context) {
                    final k = '$key-$i';
                    final open = _open.contains(k);
                    return Semantics(
                      button: true,
                      expanded: open,
                      child: InkWell(
                        borderRadius: BorderRadius.circular(6),
                        onTap: () => _fold(k),
                        child: Container(
                          padding: const EdgeInsets.symmetric(horizontal: 6),
                          decoration: BoxDecoration(
                            color: context.colors.primaryContainer,
                            borderRadius: BorderRadius.circular(6),
                          ),
                          child: Text.rich(
                            TextSpan(
                              text: '${p.text} ',
                              style: ref.copyWith(fontSize: size),
                              children: [
                                WidgetSpan(
                                  alignment: PlaceholderAlignment.middle,
                                  child: Icon(
                                    open ? Ic.chevronUp : Ic.chevronDown,
                                    size: 15,
                                    color: context.colors.primary,
                                  ),
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    );
                  },
                ),
              )
            else
              TextSpan(
                text: p.text,
                style: !p.reference
                    ? null
                    : p.line != null && _ticked.contains(p.line)
                    ? ref.copyWith(
                        decoration: TextDecoration.lineThrough,
                        color: context.frisk.muted,
                      )
                    : ref,
              ),
        ],
      ),
    );
    for (final (i, p) in step.parts.indexed) {
      if (p.recipeId != null && _open.contains('$key-$i')) {
        opened.addAll(r.subMethods.where((m) => m.id == p.recipeId));
      }
    }
    final body = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        text,
        for (final m in opened)
          Container(
            margin: const EdgeInsets.only(top: 12, bottom: 4),
            padding: const EdgeInsets.only(left: 16, top: 4, bottom: 4),
            decoration: BoxDecoration(
              border: Border(
                left: BorderSide(
                  width: 3,
                  color: context.colors.primaryContainer,
                ),
              ),
            ),
            child: _sub(r, m),
          ),
      ],
    );
    if (step.number == null) {
      return Container(
        margin: const EdgeInsets.only(top: 18),
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        decoration: BoxDecoration(
          color: context.colors.primaryContainer,
          borderRadius: radius,
        ),
        child: body,
      );
    }
    return Padding(
      padding: const EdgeInsets.only(top: 18),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Container(
            width: 32,
            height: 32,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              color: context.colors.primary,
              shape: BoxShape.circle,
            ),
            child: Text(
              '${step.number}',
              style: context.text.titleSmall!.copyWith(
                fontWeight: FontWeight.w800,
                color: context.colors.onPrimary,
              ),
            ),
          ),
          const SizedBox(width: 18),
          Expanded(
            child: Padding(padding: const EdgeInsets.only(top: 3), child: body),
          ),
        ],
      ),
    );
  }

  /// The method of a recipe used here, smaller.
  Widget _sub(RecipeView r, SubMethod m) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final s in m.sections) ...[
          if (s.name != null)
            Padding(
              padding: const EdgeInsets.only(top: 8, bottom: 4),
              child: Kicker(s.name!),
            ),
          for (final step in s.steps)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 5),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 10,
                children: [
                  CircleAvatar(
                    radius: 12,
                    backgroundColor: context.colors.primaryContainer,
                    child: step.number == null
                        ? Icon(Ic.bulb, size: 14, color: context.colors.primary)
                        : Text(
                            '${step.number}',
                            style: context.text.labelSmall!.copyWith(
                              fontSize: 13,
                              letterSpacing: 0,
                              color: context.colors.primary,
                            ),
                          ),
                  ),
                  Expanded(
                    child: Text.rich(
                      TextSpan(
                        style: const TextStyle(fontSize: 15),
                        children: [
                          for (final p in step.parts)
                            TextSpan(
                              text: p.text,
                              style: p.reference
                                  ? TextStyle(
                                      fontWeight: FontWeight.w700,
                                      color: context.colors.primary,
                                    )
                                  : null,
                            ),
                        ],
                      ),
                    ),
                  ),
                ],
              ),
            ),
        ],
        TextButton(
          onPressed: () =>
              openRecipe(context, m.id, from: r.title, servings: m.servings),
          child: Text('${l.subOpen}: ${m.title}'),
        ),
      ],
    );
  }
}

/// Recept with only those in a category.
void showRecipesTagged(String tag) {
  tagWanted.value = tag;
  Frame.instance.go(Part.recipes);
}

/// The ingredients in from the side, over the page.
class _Panel extends StatelessWidget {
  const _Panel({
    required this.open,
    required this.onClose,
    required this.child,
  });
  final bool open;
  final VoidCallback onClose;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final size = MediaQuery.sizeOf(context);
    final width = math.min(420.0, size.width * 0.86);
    final safe = MediaQuery.viewPaddingOf(context);
    return PopScope(
      canPop: !open,
      onPopInvokedWithResult: (done, _) {
        if (!done) onClose();
      },
      child: Stack(
        children: [
          IgnorePointer(
            ignoring: !open,
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: onClose,
              child: AnimatedOpacity(
                duration: const Duration(milliseconds: 200),
                opacity: open ? 1 : 0,
                child: const ColoredBox(
                  color: Color(0x880B110E),
                  child: SizedBox.expand(),
                ),
              ),
            ),
          ),
          AnimatedPositioned(
            duration: const Duration(milliseconds: 220),
            curve: Curves.easeOutCubic,
            top: 0,
            bottom: 0,
            width: width,
            right: open ? 0 : -width - 20,
            child: ExcludeSemantics(
              excluding: !open,
              child: GestureDetector(
                // pushed back out the way it came
                onHorizontalDragEnd: (d) {
                  if ((d.primaryVelocity ?? 0) > 200) onClose();
                },
                child: Material(
                  color: context.frisk.soft,
                  elevation: open ? 16 : 0,
                  borderRadius: const BorderRadius.horizontal(
                    left: Radius.circular(18),
                  ),
                  child: Padding(
                    padding: EdgeInsets.fromLTRB(18, safe.top + 14, 18, 0),
                    child: Stack(
                      children: [
                        child,
                        Positioned(
                          top: -4,
                          right: -8,
                          child: IconButton(
                            icon: const Icon(Ic.close),
                            tooltip: context.l10n.close,
                            onPressed: onClose,
                          ),
                        ),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}

/// Stays in view while what is beside it scrolls by: the ingredients beside the method.
class _Sticky extends StatefulWidget {
  const _Sticky({required this.child});
  final Widget child;

  @override
  State<_Sticky> createState() => _StickyState();
}

class _StickyState extends State<_Sticky> {
  ScrollPosition? _p;
  double _down = 0;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _p?.removeListener(_move);
    _p = Scrollable.maybeOf(context)?.position?..addListener(_move);
  }

  @override
  void dispose() {
    _p?.removeListener(_move);
    super.dispose();
  }

  void _move() {
    final me = context.findRenderObject() as RenderBox?;
    final row = context.findAncestorRenderObjectOfType<RenderFlex>();
    if (me == null || row == null || !me.hasSize || !row.hasSize) return;
    final view = _p!.viewportDimension;
    final top = me.localToGlobal(Offset.zero).dy;
    // a list longer than the window: its end comes to the window's end, then stays
    final least = math.min(16.0, view - me.size.height - 16);
    final most = math.max(0.0, row.size.height - me.size.height);
    final down = (least - top).clamp(0.0, most);
    if ((down - _down).abs() > 0.5) setState(() => _down = down);
  }

  @override
  Widget build(BuildContext context) =>
      Transform.translate(offset: Offset(0, _down), child: widget.child);
}

class _KindSheet extends StatefulWidget {
  const _KindSheet(this.kinds, {required this.grocery});
  final List<LineChoice> kinds;
  final String grocery;

  @override
  State<_KindSheet> createState() => _KindSheetState();
}

class _KindSheetState extends State<_KindSheet> {
  bool _remember = false;

  Future<void> _pick(LineChoice c) async {
    final id = c.key.split(':').last;
    if (_remember) {
      await change(
        context,
        () => core.setUsualKind(
          grocery: widget.grocery,
          kind: id == widget.grocery ? null : id,
        ),
      );
    }
    if (mounted) Navigator.pop(context, c.key);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, c) in widget.kinds.indexed)
          Padding(
            padding: const EdgeInsets.only(bottom: 6),
            child: OutlinedButton(
              style: OutlinedButton.styleFrom(
                alignment: Alignment.centerLeft,
                minimumSize: const Size(0, 48),
                shape: const RoundedRectangleBorder(
                  borderRadius: BorderRadius.all(Radius.circular(10)),
                ),
                backgroundColor: c.selected
                    ? context.colors.primaryContainer
                    : null,
                side: BorderSide(
                  width: 1.5,
                  color: c.selected
                      ? context.colors.primary
                      : context.frisk.line,
                ),
                textStyle: context.text.bodyMedium!.copyWith(
                  fontWeight: c.selected ? FontWeight.w700 : FontWeight.w400,
                ),
              ),
              onPressed: () => _pick(c),
              child: Row(
                children: [
                  Expanded(
                    child: Text.rich(
                      TextSpan(
                        text: c.name,
                        children: [
                          if (i == 0)
                            TextSpan(
                              text: ' (${l.asWritten})',
                              style: context.small,
                            ),
                        ],
                      ),
                    ),
                  ),
                  if (!c.selected && c.delta.isNotEmpty)
                    Text(c.delta, style: context.small),
                ],
              ),
            ),
          ),
        CheckboxListTile(
          contentPadding: EdgeInsets.zero,
          controlAffinity: ListTileControlAffinity.leading,
          value: _remember,
          onChanged: (v) => setState(() => _remember = v!),
          title: Text(l.rememberKind),
        ),
        Text(l.kindHelp, style: context.small),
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
  Widget build(BuildContext context) => Chips(
    children: [
      for (final x in links)
        ActionChip(label: Text(x.title), onPressed: () => onTap(x.id)),
    ],
  );
}

/// One photo at a time: pulled sideways, or by the arrows and dots.
class _Photos extends StatefulWidget {
  const _Photos(this.photos);
  final List<PhotoView> photos;

  @override
  State<_Photos> createState() => _PhotosState();
}

class _PhotosState extends State<_Photos> {
  final _pages = PageController();
  int _at = 0;

  @override
  void dispose() {
    _pages.dispose();
    super.dispose();
  }

  void _go(int i) => _pages.animateToPage(
    (i + widget.photos.length) % widget.photos.length,
    duration: const Duration(milliseconds: 250),
    curve: Curves.easeOut,
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final n = widget.photos.length;
    Widget arrow(IconData icon, String label, int to) => IconButton.filled(
      icon: Icon(icon, size: 18),
      tooltip: label,
      style: IconButton.styleFrom(
        backgroundColor: const Color(0xCCFFFFFF),
        foregroundColor: const Color(0xFF1B2420),
      ),
      onPressed: () => _go(to),
    );
    return AspectRatio(
      aspectRatio: 4 / 3,
      child: ClipRRect(
        borderRadius: radius,
        child: Stack(
          fit: StackFit.expand,
          children: [
            PageView(
              controller: _pages,
              onPageChanged: (i) => setState(() => _at = i),
              children: [
                for (final (i, p) in widget.photos.indexed)
                  Semantics(
                    image: true,
                    label: l.photoN('${i + 1}'),
                    child: Photo(p, pixels: 1400),
                  ),
              ],
            ),
            if (n > 1) ...[
              if (!context.narrow) ...[
                Align(
                  alignment: const Alignment(-0.96, 0),
                  child: arrow(Ic.chevronLeft, l.previousPhoto, _at - 1),
                ),
                Align(
                  alignment: const Alignment(0.96, 0),
                  child: arrow(Ic.chevronRight, l.nextPhoto, _at + 1),
                ),
              ],
              Positioned(
                top: 10,
                right: 10,
                child: Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 9,
                    vertical: 3,
                  ),
                  decoration: const ShapeDecoration(
                    color: Color(0x99000000),
                    shape: StadiumBorder(),
                  ),
                  child: Text(
                    '${_at + 1} / $n',
                    style: context.text.labelMedium!.copyWith(
                      fontSize: 13,
                      color: Colors.white,
                    ),
                  ),
                ),
              ),
              Positioned(
                bottom: 10,
                left: 0,
                right: 0,
                child: Row(
                  mainAxisAlignment: MainAxisAlignment.center,
                  spacing: 6,
                  children: [
                    for (var i = 0; i < n; i++)
                      Container(
                        width: 8,
                        height: 8,
                        decoration: BoxDecoration(
                          shape: BoxShape.circle,
                          color: Colors.white.withValues(
                            alpha: i == _at ? 1 : 0.5,
                          ),
                        ),
                      ),
                  ],
                ),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _Rate extends StatelessWidget {
  const _Rate(this.r);
  final RecipeView r;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Row(
      children: [
        Text(l.yourRating, style: context.muted),
        const SizedBox(width: 8),
        for (var i = 1; i <= 5; i++)
          IconButton(
            icon: const Icon(Ic.star, size: 26),
            color: i <= r.stars
                ? context.frisk.copper
                : context.frisk.starEmpty,
            constraints: const BoxConstraints.tightFor(width: 38, height: 44),
            padding: EdgeInsets.zero,
            style: IconButton.styleFrom(minimumSize: const Size(38, 44)),
            tooltip: l.starsN('$i'),
            // the same star again takes the rating away
            onPressed: () => change(
              context,
              () => core.rateRecipe(id: r.id, stars: i == r.stars ? 0 : i),
            ),
          ),
      ],
    );
  }
}
