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
) => Navigator.push(
  context,
  MaterialPageRoute(builder: (_) => AddDishPage(c, weekday)),
);

class AddDishPage extends StatefulWidget {
  const AddDishPage(this.c, this.weekday, {super.key});
  final CollectionView c;
  final int? weekday;

  @override
  State<AddDishPage> createState() => _AddDishPageState();
}

class _AddDishPageState extends State<AddDishPage> {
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
    return Scaffold(
      appBar: AppBar(title: Text(l.addIn(c.name))),
      body: Loader<List<RecipeCard>>(
        watch: _q.text,
        load: () => core.recipes(q: _q.text),
        builder: (context, found) {
          final typed = _q.text.trim();
          return PageList(
            maxWidth: 560,
            children: [
              if (c.byDay) ...[
                DayChips(
                  selected: _day,
                  none: _day == null,
                  onPicked: (d) => setState(() => _day = d),
                ),
                const SizedBox(height: 10),
              ],
              SearchField(
                controller: _q,
                hint: l.dishSearch,
                onChanged: (_) => setState(() {}),
              ),
              const SizedBox(height: 6),
              if (typed.isNotEmpty)
                ListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                  leading: const Icon(Icons.add),
                  title: Text('”$typed”'),
                  subtitle: Text(l.addAsText, style: context.small),
                  onTap: _add,
                )
              else if (c.byDay && _day != null)
                ListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                  leading: Icon(
                    Icons.auto_awesome_outlined,
                    color: context.colors.primary,
                  ),
                  title: Text(l.suggestOne),
                  onTap: _suggest,
                ),
              for (final r in found)
                ListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                  leading: SizedBox.square(
                    dimension: 48,
                    child: ClipRRect(
                      borderRadius: BorderRadius.circular(10),
                      child: Photo(
                        path: r.photo,
                        turns: r.quarterTurns,
                        pixels: 200,
                      ),
                    ),
                  ),
                  title: Text(r.title),
                  subtitle: Text(
                    [
                      if (r.minutes != null) l.minutes('${r.minutes}'),
                      if (r.kcal != null) l.kcalValue(n0(r.kcal!)),
                    ].join(' · '),
                    style: context.small,
                  ),
                  onTap: () => _add(recipe: r.id),
                ),
            ],
          );
        },
      ),
    );
  }
}
