import 'package:material_ui/material_ui.dart';

import '../food/food_page.dart';
import '../library/manage.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'dish_editor.dart';
import 'dish_page.dart';

/// A place to unfold, asked for from a dish's page.
final placeWanted = ValueNotifier<String?>(null);

/// Ute: the dishes one has had, then the places, each with its dishes.
class OutPart extends StatefulWidget {
  const OutPart({super.key});

  @override
  State<OutPart> createState() => _OutPartState();
}

class _OutPartState extends State<OutPart> {
  final _open = <String>{};

  @override
  void initState() {
    super.initState();
    placeWanted.addListener(_wanted);
    _wanted();
  }

  @override
  void dispose() {
    placeWanted.removeListener(_wanted);
    super.dispose();
  }

  void _wanted() {
    final p = placeWanted.value;
    if (p == null) return;
    placeWanted.value = null;
    FoodQuery.instance.clear();
    _open.add(p);
    if (mounted) setState(() {});
  }

  Future<void> _new([String? place]) async {
    final id = await openDishEditor(context, place: place);
    if (id != null && mounted) openDish(context, id);
  }

  Future<void> _newPlace() async {
    final id = await editPlace(context);
    if (id != null && mounted) setState(() => _open.add(id));
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<(OutView, FoodList)>(
      load: () async => (await core.out(q: ''), await core.myDishes(limit: 6)),
      builder: (context, data) {
        final (v, mine) = data;
        return FoodFrame(
          Food.out,
          action: PageAction(
            l.newDish,
            null,
            menu: [
              Cmd(Ic.utensils, l.newDish, _new),
              Cmd(Ic.pin, l.newPlace, _newPlace),
            ],
          ),
          slivers: [
            SliverList.list(
              children: [
                if (v.places.isEmpty)
                  Empty(icon: Ic.pin, title: l.noPlaces, help: l.noPlacesHelp),
                if (mine.count > 0) ...[
                  FoodHead(l.yours, per: l.perPortionShort, top: 0),
                  for (final r in mine.rows) FoodTile(r, key: ValueKey(r.id)),
                ],
                if (v.places.isNotEmpty) ...[
                  FoodHead(
                    l.allPlaces,
                    per: l.perPortionShort,
                    top: mine.count > 0 ? 22 : 0,
                  ),
                  const Divider(height: 1),
                ],
                for (final p in v.places)
                  _Place(
                    p,
                    key: ValueKey(p.id),
                    open: _open.contains(p.id),
                    onToggle: (on) => setState(
                      () => on ? _open.add(p.id) : _open.remove(p.id),
                    ),
                    onNew: () => _new(p.id),
                  ),
              ],
            ),
          ],
        );
      },
    );
  }
}

/// A place: what is good to know about it, its dishes, and changing it.
class _Place extends StatelessWidget {
  const _Place(
    this.p, {
    super.key,
    required this.open,
    required this.onToggle,
    required this.onNew,
  });
  final PlaceRow p;
  final bool open;
  final ValueChanged<bool> onToggle;
  final VoidCallback onNew;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Fold(
      size: FoldSize.large,
      title: p.name,
      trailing: l.nDishes(p.dishes),
      open: open,
      onToggle: onToggle,
      child: Loader<PlaceView>(
        load: () => core.place(id: p.id, q: ''),
        builder: (context, v) => Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (v.note.isNotEmpty)
              Padding(
                padding: const EdgeInsets.fromLTRB(4, 0, 4, 10),
                child: SelectableText(v.note, style: context.small),
              ),
            if (v.dishes.isEmpty)
              Padding(
                padding: const EdgeInsets.all(4),
                child: Text(l.noDishes, style: context.small),
              ),
            for (final d in v.dishes)
              LibraryRow(
                name: d.name,
                kcal: d.kcal,
                onTap: () => openDish(context, d.id),
              ),
            Wrap(
              spacing: 18,
              children: [
                TextButton.icon(
                  onPressed: onNew,
                  icon: const Icon(Ic.plus),
                  label: Text(l.newDishAt(p.name)),
                ),
                TextButton.icon(
                  onPressed: () => editPlace(context, now: v),
                  icon: const Icon(Ic.edit),
                  label: Text(l.editPlace),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// A new place, or another name and note for one (or away with it). Its id when saved.
Future<String?> editPlace(BuildContext context, {PlaceView? now}) =>
    showAppSheet<String>(
      context,
      (_) => _PlaceSheet(now),
      title: now == null ? context.l10n.newPlace : context.l10n.editPlace,
    );

class _PlaceSheet extends StatefulWidget {
  const _PlaceSheet(this.now);
  final PlaceView? now;

  @override
  State<_PlaceSheet> createState() => _PlaceSheetState();
}

class _PlaceSheetState extends State<_PlaceSheet> {
  late final _name = TextEditingController(text: widget.now?.name);
  late final _note = TextEditingController(text: widget.now?.note);

  @override
  void dispose() {
    _name.dispose();
    _note.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    String? id;
    await change(
      context,
      () async => id = await core.savePlace(
        id: widget.now?.id,
        name: _name.text,
        note: _note.text,
      ),
    );
    if (id != null && mounted) Navigator.pop(context, id);
  }

  void _delete() => takeAway(
    context,
    'place',
    widget.now!.id,
    context.l10n.placeRemoved(widget.now!.name, '${widget.now!.count}'),
    leave: true,
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextBox(
          controller: _name,
          label: l.name,
          autofocus: widget.now == null,
          capitals: TextCapitalization.words,
        ),
        const SizedBox(height: 16),
        TextBox(controller: _note, label: l.noteLabel, maxLines: null),
        SheetActions(
          main: FilledButton(onPressed: _save, child: Text(l.save)),
          onRemove: widget.now == null ? null : _delete,
        ),
      ],
    );
  }
}
