import 'package:material_ui/material_ui.dart';

import '../log/log_sheet.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'dish_editor.dart';
import 'dish_page.dart';

/// What a dish tapped is logged to; null when only looking.
typedef LogTo = ({String day, String meal});

/// "Äta ute": the places and their dishes. With `log`, a dish tapped is logged, and
/// the meal it went to is returned.
Future<String?> openOut(BuildContext context, {LogTo? log}) => Navigator.push(
  context,
  MaterialPageRoute<String>(builder: (_) => OutPage(log: log)),
);

Future<String?> openPlace(BuildContext context, String id, {LogTo? log}) =>
    Navigator.push(
      context,
      MaterialPageRoute<String>(
        builder: (_) => PlacePage(id: id, log: log),
      ),
    );

/// A dish tapped, or just made: logged (then these pages close), or its own page.
Future<void> _use(BuildContext context, String dish, LogTo? log) async {
  if (log == null) return openDish(context, dish);
  final meal = await openAmount(
    context,
    day: log.day,
    meal: log.meal,
    kind: 'dish',
    id: dish,
  );
  if (meal != null && context.mounted) Navigator.pop(context, meal);
}

Future<void> _new(BuildContext context, {String? place, LogTo? log}) async {
  final id = await openDishEditor(context, place: place);
  if (id != null && context.mounted) await _use(context, id, log);
}

class _DishTile extends StatelessWidget {
  const _DishTile(this.d, {required this.log, this.showPlace = false});
  final DishRow d;
  final LogTo? log;
  final bool showPlace;

  @override
  Widget build(BuildContext context) => ListTile(
    contentPadding: const EdgeInsets.symmetric(horizontal: 4),
    title: Text(d.name),
    subtitle: showPlace ? Text(d.place, style: context.small) : null,
    trailing: d.kcal == null
        ? null
        : Text(context.l10n.kcalValue(n0(d.kcal!)), style: context.small),
    onTap: () => _use(context, d.id, log),
  );
}

class OutPage extends StatefulWidget {
  const OutPage({super.key, this.log});
  final LogTo? log;

  @override
  State<OutPage> createState() => _OutPageState();
}

class _OutPageState extends State<OutPage> {
  final _q = TextEditingController();

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  Future<void> _open(String place) async {
    final meal = await openPlace(context, place, log: widget.log);
    if (meal != null && mounted) Navigator.pop(context, meal);
  }

  Future<void> _newPlace() async {
    final id = await editPlace(context);
    if (id != null && mounted) await _open(id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    Widget place(PlaceRow p) => ListTile(
      contentPadding: const EdgeInsets.symmetric(horizontal: 4),
      leading: Icon(Icons.storefront_outlined, color: context.colors.primary),
      title: Text(p.name),
      trailing: Text('${p.dishes}', style: context.small),
      onTap: () => _open(p.id),
    );
    return Scaffold(
      appBar: AppBar(
        title: Text(l.eatingOut),
        actions: [
          IconButton(
            icon: const Icon(Icons.add_business_outlined),
            tooltip: l.newPlace,
            onPressed: _newPlace,
          ),
        ],
      ),
      floatingActionButton: FloatingActionButton.extended(
        heroTag: null,
        onPressed: () => _new(context, log: widget.log),
        icon: const Icon(Icons.add),
        label: Text(l.newDish),
      ),
      body: Loader<OutView>(
        watch: q,
        load: () => core.out(q: q),
        builder: (context, v) => PageList(
          maxWidth: 640,
          children: [
            SearchField(
              controller: _q,
              hint: l.outSearch,
              onChanged: (_) => setState(() {}),
            ),
            if (v.places.isEmpty && v.dishes.isEmpty)
              q.isEmpty
                  ? Empty(
                      icon: Icons.storefront_outlined,
                      title: l.noPlaces,
                      help: l.noPlacesHelp,
                    )
                  : Empty(icon: Icons.search_off, title: l.nothingFound(q)),
            if (v.lately.isNotEmpty) ...[
              Heading(l.recent),
              for (final p in v.lately) place(p),
              Heading(l.allPlaces),
            ],
            for (final p in v.places) place(p),
            if (v.dishes.isNotEmpty) ...[
              if (v.places.isNotEmpty) Heading(l.dishes),
              for (final d in v.dishes)
                _DishTile(d, log: widget.log, showPlace: true),
            ],
            const SizedBox(height: 72),
          ],
        ),
      ),
    );
  }
}

/// A place and its dishes.
class PlacePage extends StatefulWidget {
  const PlacePage({super.key, required this.id, this.log});
  final String id;
  final LogTo? log;

  @override
  State<PlacePage> createState() => _PlacePageState();
}

class _PlacePageState extends State<PlacePage> {
  final _q = TextEditingController();

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  Future<void> _delete(PlaceView p) async {
    final l = context.l10n;
    if (!await confirm(
          context,
          l.removePlace(p.name),
          help: l.removePlaceHelp('${p.count}'),
          yes: l.remove,
        ) ||
        !mounted) {
      return;
    }
    // leave first: this page must not try to show what is gone
    Navigator.pop(context);
    await core.deletePlace(id: p.id);
    Changes.instance.bump();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    return Loader<PlaceView>(
      watch: q,
      load: () => core.place(id: widget.id, q: q),
      builder: (context, p) => Scaffold(
        appBar: AppBar(
          title: Text(p.name),
          actions: [
            PopupMenuButton<void>(
              itemBuilder: (_) => [
                PopupMenuItem(
                  onTap: () => editPlace(context, now: p),
                  child: Text(l.edit),
                ),
                PopupMenuItem(onTap: () => _delete(p), child: Text(l.remove)),
              ],
            ),
          ],
        ),
        floatingActionButton: FloatingActionButton.extended(
          heroTag: null,
          onPressed: () => _new(context, place: p.id, log: widget.log),
          icon: const Icon(Icons.add),
          label: Text(l.newDish),
        ),
        body: PageList(
          maxWidth: 640,
          children: [
            if (p.note.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(bottom: 12),
                child: SelectableText(p.note, style: context.small),
              ),
            if (p.count > 8)
              SearchField(
                controller: _q,
                hint: l.placeSearch,
                onChanged: (_) => setState(() {}),
              ),
            if (p.dishes.isEmpty)
              q.isEmpty
                  ? Empty(icon: Icons.restaurant, title: l.noDishes)
                  : Empty(icon: Icons.search_off, title: l.nothingFound(q)),
            for (final d in p.dishes) _DishTile(d, log: widget.log),
            const SizedBox(height: 72),
          ],
        ),
      ),
    );
  }
}

/// A new place, or another name and note for one. Its id when saved.
Future<String?> editPlace(BuildContext context, {PlaceView? now}) =>
    showAppSheet<String>(context, (_) => _PlaceSheet(now));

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

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(
            widget.now == null ? l.newPlace : l.editPlace,
            style: context.text.titleLarge,
          ),
          const SizedBox(height: 14),
          TextField(
            controller: _name,
            autofocus: widget.now == null,
            textCapitalization: TextCapitalization.words,
            decoration: InputDecoration(labelText: l.name),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: _note,
            maxLines: null,
            textCapitalization: TextCapitalization.sentences,
            decoration: InputDecoration(labelText: l.noteLabel),
          ),
          const SizedBox(height: 16),
          FilledButton(onPressed: _save, child: Text(l.save)),
        ],
      ),
    );
  }
}
