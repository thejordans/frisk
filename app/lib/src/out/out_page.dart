import 'package:material_ui/material_ui.dart';

import '../library/library_page.dart';
import '../library/manage.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'dish_editor.dart';
import 'dish_page.dart';

/// A place to unfold, asked for from a dish's page.
final placeWanted = ValueNotifier<String?>(null);

/// Ute: the places we eat at, each with its dishes.
class OutPage extends StatefulWidget {
  const OutPage({super.key});

  @override
  State<OutPage> createState() => _OutPageState();
}

class _OutPageState extends State<OutPage> {
  final _q = TextEditingController();
  final _focus = FocusNode();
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
    _q.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _wanted() {
    final p = placeWanted.value;
    if (p == null) return;
    placeWanted.value = null;
    _q.clear();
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
    final q = _q.text.trim();
    return Loader<OutView>(
      watch: q,
      load: () => core.out(q: q),
      builder: (context, v) => AppPage(
        part: Part.library,
        tabs: libraryTabs(l),
        title: l.eatOut,
        search: _focus,
        action: PageAction(l.newDish, _new),
        wide: [
          OutlinedButton.icon(
            onPressed: _newPlace,
            icon: const Icon(Ic.pin),
            label: Text(l.newPlace),
          ),
          FilledButton.icon(
            onPressed: _new,
            icon: const Icon(Ic.plus),
            label: Text(l.newDish),
          ),
        ],
        head: [
          Text(l.outLede, style: context.muted),
          const SizedBox(height: 14),
          if (context.narrow) ...[
            Align(
              alignment: Alignment.centerLeft,
              child: OutlinedButton.icon(
                onPressed: _newPlace,
                icon: const Icon(Ic.pin),
                label: Text(l.newPlace),
              ),
            ),
            const SizedBox(height: 14),
          ],
          SearchField(
            controller: _q,
            focusNode: _focus,
            hint: l.outSearch,
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 18),
          const Divider(height: 1),
        ],
        children: [
          if (v.places.isEmpty && v.dishes.isEmpty)
            q.isEmpty
                ? Empty(icon: Ic.pin, title: l.noPlaces, help: l.noPlacesHelp)
                : Empty(icon: Ic.search, title: l.nothingFound(q)),
          for (final p in v.places)
            _Place(
              p,
              key: ValueKey(p.id),
              open: _open.contains(p.id),
              onToggle: (on) =>
                  setState(() => on ? _open.add(p.id) : _open.remove(p.id)),
              onNew: () => _new(p.id),
            ),
          if (v.dishes.isNotEmpty) ...[
            Heading(l.dishes),
            for (final d in v.dishes)
              Hit(
                title: d.name,
                detail: d.place,
                value: d.kcal == null ? '' : l.kcalValue(n0(d.kcal!)),
                onTap: () => openDish(context, d.id),
              ),
          ],
        ],
      ),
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
              LibraryRow(name: d.name, onTap: () => openDish(context, d.id)),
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

  Future<void> _delete() async {
    final l = context.l10n;
    final p = widget.now!;
    if (!await confirm(
          context,
          l.removePlace(p.name),
          help: l.removePlaceHelp('${p.count}'),
          yes: l.remove,
        ) ||
        !mounted) {
      return;
    }
    if (await change(context, () => core.deletePlace(id: p.id)) && mounted) {
      Navigator.pop(context);
    }
  }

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
