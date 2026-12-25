import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../library/grocery_page.dart';
import '../recipes/recipe_page.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// "Fisk, som veckan behöver · 5 växter du inte ätit i veckan"
String whyText(L10n l, RecipeTip r) {
  final s = [
    for (final w in r.why)
      switch (w) {
        'fish' => l.whyFish,
        'legumes' => l.whyLegumes,
        'new_plants' => l.whyNewPlants('${r.newPlants}'),
        'colors' => l.whyColors,
        'greens' => l.whyGreens,
        _ => l.whyNourishing,
      },
  ].join(' · ');
  return s.isEmpty ? s : s[0].toUpperCase() + s.substring(1);
}

/// "Förslag för dig" while finding something to log: folded, so it is never in the way.
class LogSuggestions extends StatelessWidget {
  const LogSuggestions({
    super.key,
    required this.day,
    required this.onRecipe,
    required this.onFood,
  });

  final String day;
  final ValueChanged<String> onRecipe, onFood;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<LogTips>(
      load: () => core.logTips(day: day),
      loading: const SizedBox.shrink(),
      builder: (context, t) => t.recipes.isEmpty && t.foods.isEmpty
          ? const SizedBox.shrink()
          : Fold(
              title: l.suggestions,
              trailing: '${t.recipes.length + t.foods.length}',
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (final r in t.recipes)
                    Hit(
                      icon: Ic.sparkle,
                      title: r.title,
                      detail: whyText(l, r),
                      value: r.kcal == null ? '' : l.kcalValue(n0(r.kcal!)),
                      onTap: () => onRecipe(r.id),
                    ),
                  if (t.foods.isNotEmpty)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 12),
                      child: Chips(
                        children: [
                          for (final f in t.foods)
                            ActionChip(
                              avatar: ColorDot(f.color),
                              label: Text(f.name),
                              onPressed: () => onFood(f.id),
                            ),
                        ],
                      ),
                    ),
                ],
              ),
            ),
    );
  }
}

/// "Bra att ha hemma den här veckan": chips over a shopping list; a tap adds it.
class ListSuggestions extends StatelessWidget {
  const ListSuggestions({super.key, required this.list, required this.onAdd});
  final String list;
  final ValueChanged<String> onAdd;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<List<FoodTip>>(
      load: () => core.listTips(list: list, today: today()),
      loading: const SizedBox.shrink(),
      builder: (context, tips) => tips.isEmpty
          ? const SizedBox.shrink()
          : Padding(
              padding: const EdgeInsets.only(bottom: 14),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Row(
                    spacing: 8,
                    children: [
                      Icon(Ic.sparkle, size: 16, color: context.colors.primary),
                      Expanded(child: Text(l.goodAtHome, style: context.small)),
                    ],
                  ),
                  const SizedBox(height: 8),
                  Chips(
                    children: [
                      for (final t in tips)
                        ActionChip(
                          avatar: Icon(
                            Ic.plus,
                            size: 16,
                            color: context.colors.onSurface,
                          ),
                          label: t.color == null
                              ? Text(t.name)
                              : Row(
                                  mainAxisSize: MainAxisSize.min,
                                  spacing: 6,
                                  children: [
                                    ColorDot(t.color, size: 10),
                                    Flexible(child: Text(t.name)),
                                  ],
                                ),
                          tooltip: switch (t.why) {
                            'fish' => l.homeFish,
                            'legumes' => l.homeLegumes,
                            'color' => l.homeColor,
                            _ => l.homePlants,
                          },
                          onPressed: () => onAdd(t.name),
                        ),
                    ],
                  ),
                ],
              ),
            ),
    );
  }
}

/// What there is to say of a bar in Balans: today's colours and the week's plants, what
/// would fill it (or stand in its place), and why it is there.
class BarMore extends StatefulWidget {
  const BarMore({super.key, required this.day, required this.bar});
  final String day;
  final BalanceBar bar;

  @override
  State<BarMore> createState() => _BarMoreState();
}

class _BarMoreState extends State<BarMore> {
  /// Other suggestions each time.
  int _turn = 0;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final b = widget.bar;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 8,
      children: [
        if (b.colors.isNotEmpty)
          Wrap(
            spacing: 8,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [
              Text(l.colorsToday, style: context.small),
              for (final c in b.colors)
                Tooltip(
                  message:
                      '${plantColor(l, c.key)}${c.eaten ? '' : ' (${l.colorMissing})'}',
                  child: Semantics(
                    label:
                        '${plantColor(l, c.key)}${c.eaten ? '' : ', ${l.colorMissing}'}',
                    child: ColorDot(c.key, on: c.eaten),
                  ),
                ),
            ],
          ),
        if (b.plants != null)
          Text.rich(
            TextSpan(
              text: '${l.plantsWeek} ',
              children: [
                TextSpan(
                  text: '${b.plants}',
                  style: TextStyle(
                    color: context.colors.onSurface,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                TextSpan(text: ' ${l.ofMax('', '${b.plantsOf ?? 30}').trim()}'),
              ],
            ),
            style: context.small,
          ),
        Loader<BarTips>(
          watch: _turn,
          load: () => core.barTips(day: widget.day, bar: b.key, turn: _turn),
          loading: const SizedBox(height: 40),
          builder: (context, t) => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 8,
            children: [
              if (t.recipes.isNotEmpty || t.foods.isNotEmpty) ...[
                Text(
                  b.limit ? l.insteadOf : l.fillsIt,
                  style: context.text.titleSmall,
                ),
                Wrap(
                  spacing: 6,
                  runSpacing: 6,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    for (final r in t.recipes)
                      _TryChip(
                        Ic.utensils,
                        r.title,
                        () => leaveFor(context, (p) => openRecipe(p, r.id)),
                      ),
                    for (final f in t.foods)
                      _TryChip(
                        Ic.leaf,
                        f.title,
                        () => leaveFor(context, (p) => openGrocery(p, f.id)),
                      ),
                    IconButton(
                      icon: const Icon(Ic.dice),
                      iconSize: 18,
                      constraints: const BoxConstraints.tightFor(
                        width: 34,
                        height: 34,
                      ),
                      padding: EdgeInsets.zero,
                      tooltip: l.otherTips,
                      onPressed: () => setState(() => _turn++),
                    ),
                  ],
                ),
              ],
              if (t.advice != null) ...[
                const SizedBox(height: 10),
                Text(l.whyAdvice, style: context.text.titleSmall),
                _Advice(t.advice!),
              ],
            ],
          ),
        ),
      ],
    );
  }
}

class _TryChip extends StatelessWidget {
  const _TryChip(this.icon, this.text, this.onTap);
  final IconData icon;
  final String text;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Material(
    color: context.colors.primaryContainer,
    shape: const StadiumBorder(),
    clipBehavior: Clip.antiAlias,
    child: InkWell(
      onTap: onTap,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 7),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: 6,
          children: [
            Icon(icon, size: 15, color: context.colors.primary),
            Flexible(
              child: Text(
                text,
                style: context.small.copyWith(
                  color: context.colors.primary,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ),
          ],
        ),
      ),
    ),
  );
}

/// A piece of advice from Livsmedelsverket, with where to read more.
class _Advice extends StatelessWidget {
  const _Advice(this.a, {this.measure = false});
  final AdviceView a;
  final bool measure;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 4,
      children: [
        Text(a.title, style: context.text.titleSmall!.copyWith(fontSize: 17)),
        Text(a.text, style: context.text.bodyMedium),
        if (measure && a.measure.isNotEmpty)
          Text.rich(
            TextSpan(
              text: '${l.inApp} ',
              style: const TextStyle(fontWeight: FontWeight.w700),
              children: [
                TextSpan(
                  text: a.measure,
                  style: const TextStyle(fontWeight: FontWeight.w400),
                ),
              ],
            ),
            style: context.small,
          ),
        TextButton.icon(
          style: TextButton.styleFrom(
            padding: EdgeInsets.zero,
            minimumSize: const Size(0, 36),
          ),
          onPressed: () =>
              launchUrl(Uri.parse(a.url), mode: LaunchMode.externalApplication),
          iconAlignment: IconAlignment.end,
          icon: const Icon(Ic.open, size: 16),
          label: Text(l.readMore),
        ),
      ],
    );
  }
}

/// Kostråd: what Balans is built on.
Future<void> openAdvice(BuildContext context, {Part part = Part.log}) =>
    pushPage(
      context,
      (context) => AppPage(
        part: part,
        back: part == Part.log ? context.l10n.navLog : context.l10n.navProfile,
        title: context.l10n.adviceTitle,
        maxWidth: 640,
        children: [
          Text(context.l10n.adviceIntro),
          Loader<List<AdviceView>>(
            load: core.allAdvice,
            builder: (context, all) => Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final a in all)
                  Padding(
                    padding: const EdgeInsets.only(top: 14),
                    child: Panel(child: _Advice(a, measure: true)),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
