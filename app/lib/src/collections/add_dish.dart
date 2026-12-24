import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'collection_page.dart';
import 'collection_sheets.dart';

/// Finding a recipe for a collection, or writing what it is ("Takeaway").
Future<void> openAddDish(
  BuildContext context,
  CollectionView c,
  int? weekday,
) => showAppSheet<void>(
  context,
  (_) => _AddDish(c, weekday),
  title: c.byDay ? context.l10n.addDish : context.l10n.addRecipeTo,
  scroll: false,
  tall: true,
  width: 560,
);

class _AddDish extends StatefulWidget {
  const _AddDish(this.c, this.weekday);
  final CollectionView c;
  final int? weekday;

  @override
  State<_AddDish> createState() => _AddDishState();
}

class _AddDishState extends State<_AddDish> {
  final _q = TextEditingController();
  late int? _day = widget.weekday;

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  Future<void> _add({String? recipe}) async {
    final ok = await change(
      context,
      () => core.addToCollection(
        collection: widget.c.id,
        recipe: recipe,
        title: _q.text,
        weekday: _day,
      ),
    );
    if (ok && mounted) Navigator.pop(context);
  }

  Future<void> _suggest() async {
    final navigator = Navigator.of(context);
    await suggestFor(context, widget.c.id, _day);
    navigator.pop();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final c = widget.c;
    final typed = _q.text.trim();
    return Loader<List<RecipeCard>>(
      watch: typed,
      load: () => core.recipes(q: typed),
      builder: (context, found) => CustomScrollView(
        keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
        slivers: [
          SliverToBoxAdapter(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 12,
              children: [
                if (c.byDay)
                  DayChips(
                    c,
                    selected: _day,
                    onPicked: (d) => setState(() => _day = d),
                  ),
                SearchField(
                  controller: _q,
                  hint: l.dishSearch,
                  autofocus: !context.narrow,
                  onChanged: (_) => setState(() {}),
                  onSubmitted: (_) {
                    if (typed.isEmpty) return;
                    found.length == 1 ? _add(recipe: found.single.id) : _add();
                  },
                ),
                if (typed.isNotEmpty)
                  ChoiceRow(
                    dashed: true,
                    icon: Ic.plus,
                    title: '”$typed”',
                    detail: l.addAsText,
                    onTap: _add,
                  )
                else ...[
                  if (c.byDay && _day != null)
                    OutlinedButton.icon(
                      onPressed: _suggest,
                      icon: const Icon(Ic.sparkle),
                      label: Text(l.suggestOne),
                    ),
                  Text(l.freeTextHint, style: context.small),
                ],
              ],
            ),
          ),
          SliverList.builder(
            itemCount: found.length,
            itemBuilder: (context, i) {
              final r = found[i];
              return ChoiceRow(
                picture: Photo(r.photo, pixels: 200),
                title: r.title,
                detail: [
                  if (r.minutes != null) l.minutes('${r.minutes}'),
                  if (r.kcal != null) l.kcalValue(n0(r.kcal!)),
                ].join(' · '),
                onTap: () => _add(recipe: r.id),
              );
            },
          ),
        ],
      ),
    );
  }
}
