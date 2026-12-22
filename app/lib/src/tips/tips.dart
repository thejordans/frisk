import 'package:intl/intl.dart';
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

/// A plant's colour, as a dot; a ring when it is missing.
class ColorDot extends StatelessWidget {
  const ColorDot(this.color, {super.key, this.filled = true});
  final String? color;
  final bool filled;

  @override
  Widget build(BuildContext context) {
    final c = switch (color) {
      'red' => const Color(0xFFC8473A),
      'orange' => const Color(0xFFE3963E),
      'green' => const Color(0xFF4E9A5B),
      'purple' => const Color(0xFF7E5A9B),
      _ => const Color(0xFFD9D3C3),
    };
    return Container(
      width: 14,
      height: 14,
      decoration: BoxDecoration(
        shape: BoxShape.circle,
        color: filled ? c : null,
        border: Border.all(color: c, width: 2),
      ),
    );
  }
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
                    ListTile(
                      contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                      leading: Icon(
                        Icons.auto_awesome_outlined,
                        color: context.colors.primary,
                      ),
                      title: Text(r.title),
                      subtitle: Text(whyText(l, r), style: context.small),
                      trailing: r.kcal == null
                          ? null
                          : Text(
                              l.perPortion(n0(r.kcal!)),
                              style: context.small,
                            ),
                      onTap: () => onRecipe(r.id),
                    ),
                  if (t.foods.isNotEmpty) ...[
                    const SizedBox(height: 6),
                    Text(l.colorsLeft, style: context.small),
                    const SizedBox(height: 6),
                    Wrap(
                      spacing: 8,
                      runSpacing: 4,
                      children: [
                        for (final f in t.foods)
                          ActionChip(
                            avatar: ColorDot(f.color),
                            label: Text(f.name),
                            onPressed: () => onFood(f.id),
                          ),
                      ],
                    ),
                    const SizedBox(height: 8),
                  ],
                ],
              ),
            ),
    );
  }
}

/// "Bra att ha hemma den här veckan" under a shopping list; a tap adds it.
class ListSuggestions extends StatelessWidget {
  const ListSuggestions({super.key, required this.list});
  final String list;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<List<FoodTip>>(
      load: () => core.listTips(list: list, today: today()),
      loading: const SizedBox.shrink(),
      builder: (context, tips) => tips.isEmpty
          ? const SizedBox.shrink()
          : Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Heading(l.goodAtHome),
                for (final t in tips)
                  ListTile(
                    contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                    title: Text(t.name),
                    subtitle: Text(switch (t.why) {
                      'fish' => l.homeFish,
                      'legumes' => l.homeLegumes,
                      'color' => l.homeColor,
                      _ => l.homePlants,
                    }, style: context.small),
                    trailing: IconButton(
                      icon: const Icon(Icons.add),
                      tooltip: '${l.add}: ${t.name}',
                      onPressed: () => change(
                        context,
                        () => core.addListItem(list: list, text: t.name),
                      ),
                    ),
                  ),
              ],
            ),
    );
  }
}

/// A bar in Balans, opened: how it stands, what would fill it and why it is there.
Future<void> openBar(
  BuildContext context, {
  required String day,
  required BalanceBar bar,
  required String name,
}) => showAppSheet<void>(context, (_) => _BarSheet(day, bar, name));

class _BarSheet extends StatefulWidget {
  const _BarSheet(this.day, this.bar, this.name);
  final String day;
  final BalanceBar bar;
  final String name;

  @override
  State<_BarSheet> createState() => _BarSheetState();
}

class _BarSheetState extends State<_BarSheet> {
  /// Other suggestions each time.
  int _turn = 0;

  String _value(L10n l, BarTips t) {
    final b = widget.bar;
    final (v, of) = (numText(b.value), numText(b.target));
    if (t.unit == 'days') return l.barDays(v, of);
    if (b.limit) {
      return t.days.isEmpty
          ? l.barLimit('$v ${t.unit}', '$of ${t.unit}')
          : l.barLimitWeek('$v ${t.unit}', '$of ${t.unit}');
    }
    return l.barOf(v, '$of ${t.unit}');
  }

  void _open(Future<void> Function(BuildContext, String) page, String id) {
    final navigator = Navigator.of(context);
    navigator.pop();
    page(navigator.context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<BarTips>(
      watch: _turn,
      load: () =>
          core.barTips(day: widget.day, bar: widget.bar.key, turn: _turn),
      builder: (context, t) => SingleChildScrollView(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(widget.name, style: context.text.titleLarge),
            const SizedBox(height: 4),
            Text(_value(l, t)),
            if (t.processed != null)
              Text(l.barProcessed(n0(t.processed!)), style: context.small),
            if (t.colors.isNotEmpty) ...[
              const SizedBox(height: 12),
              Wrap(
                spacing: 14,
                runSpacing: 6,
                children: [
                  for (final c in t.colors)
                    MergeSemantics(
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          ColorDot(c.key, filled: c.eaten),
                          const SizedBox(width: 6),
                          Text(
                            switch (c.key) {
                              'red' => l.colorRed,
                              'orange' => l.colorOrange,
                              'green' => l.colorGreen,
                              'purple' => l.colorPurple,
                              _ => l.colorWhite,
                            },
                            style: context.small,
                            semanticsLabel: c.eaten ? null : l.colorMissing,
                          ),
                        ],
                      ),
                    ),
                ],
              ),
            ],
            if (t.plants != null) ...[
              const SizedBox(height: 8),
              Text(l.barPlants('${t.plants}', '${t.plantsOf ?? 30}')),
            ],
            if (t.days.isNotEmpty) ...[
              const SizedBox(height: 12),
              Row(
                children: [
                  for (final d in t.days)
                    Padding(
                      padding: const EdgeInsets.only(right: 8),
                      child: Semantics(
                        label: '${dayName(l, d.day)}: ${d.had ? l.yes : l.no}',
                        child: ExcludeSemantics(
                          child: CircleAvatar(
                            radius: 14,
                            backgroundColor: d.had
                                ? (widget.bar.limit
                                      ? context.frisk.copper
                                      : context.colors.primary)
                                : context.frisk.line,
                            child: Text(
                              DateFormat('EEEEE', 'sv').format(dayOf(d.day)),
                              style: context.small.copyWith(
                                color: d.had ? context.colors.onPrimary : null,
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            ],
            if (t.recipes.isNotEmpty || t.foods.isNotEmpty) ...[
              Heading(
                l.tryThese,
                trailing: IconButton(
                  icon: const Icon(Icons.casino_outlined),
                  tooltip: l.otherTips,
                  onPressed: () => setState(() => _turn++),
                ),
              ),
              Wrap(
                spacing: 8,
                runSpacing: 4,
                children: [
                  for (final r in t.recipes)
                    ActionChip(
                      avatar: const Icon(Icons.menu_book_outlined, size: 18),
                      label: Text(r.title),
                      onPressed: () => _open(openRecipe, r.id),
                    ),
                  for (final f in t.foods)
                    ActionChip(
                      avatar: const Icon(Icons.eco_outlined, size: 18),
                      label: Text(f.title),
                      onPressed: () => _open(openGrocery, f.id),
                    ),
                ],
              ),
            ],
            if (t.advice != null) ...[
              Heading(l.why),
              _Advice(t.advice!),
              TextButton(
                onPressed: () {
                  final navigator = Navigator.of(context)..pop();
                  openAdvice(navigator.context);
                },
                child: Text(l.allAdvice),
              ),
            ],
          ],
        ),
      ),
    );
  }
}

class _Advice extends StatelessWidget {
  const _Advice(this.a, {this.measure = false});
  final AdviceView a;
  final bool measure;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(a.title, style: context.text.titleMedium),
        const SizedBox(height: 4),
        Text(a.text),
        if (measure && a.measure.isNotEmpty) ...[
          const SizedBox(height: 4),
          Text(a.measure, style: context.small),
        ],
        TextButton.icon(
          style: TextButton.styleFrom(padding: EdgeInsets.zero),
          onPressed: () =>
              launchUrl(Uri.parse(a.url), mode: LaunchMode.externalApplication),
          icon: const Icon(Icons.open_in_new, size: 18),
          label: Text(l.readMore),
        ),
      ],
    );
  }
}

/// Kostråd: what Balans is built on.
Future<void> openAdvice(BuildContext context) => Navigator.push(
  context,
  MaterialPageRoute(
    builder: (context) => Scaffold(
      appBar: AppBar(title: Text(context.l10n.adviceTitle)),
      body: Loader<List<AdviceView>>(
        load: core.allAdvice,
        builder: (context, all) => PageList(
          maxWidth: 640,
          children: [
            Text(context.l10n.adviceIntro),
            for (final a in all)
              Padding(
                padding: const EdgeInsets.only(top: 24),
                child: _Advice(a, measure: true),
              ),
          ],
        ),
      ),
    ),
  ),
);
