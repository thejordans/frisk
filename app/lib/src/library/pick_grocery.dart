import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../ui/widgets.dart';

typedef _Found = ({String id, String name, String detail});

/// Finds one of the library's ingredients (not `without`): its id, or null.
Future<String?> pickGrocery(
  BuildContext context, {
  required String title,
  String? without,
}) => _pick(
  context,
  title: title,
  hint: context.l10n.librarySearch,
  find: (q) async => [
    for (final g in q.isEmpty ? const [] : await core.library_(q: q))
      if (g.id != without) (id: g.id, name: g.name, detail: g.detail),
  ],
);

/// Finds one of our recipes: its id, or null.
Future<String?> pickRecipe(BuildContext context, {required String title}) =>
    _pick(
      context,
      title: title,
      hint: context.l10n.recipeSearch,
      find: (q) async => [
        for (final r in await core.recipes(q: q))
          (id: r.id, name: r.title, detail: r.tags.join(' · ')),
      ],
    );

Future<String?> _pick(
  BuildContext context, {
  required String title,
  required String hint,
  required Future<List<_Found>> Function(String q) find,
}) => Navigator.push<String>(
  context,
  MaterialPageRoute(builder: (_) => _PickPage(title, hint, find)),
);

class _PickPage extends StatefulWidget {
  const _PickPage(this.title, this.hint, this.find);
  final String title, hint;
  final Future<List<_Found>> Function(String q) find;

  @override
  State<_PickPage> createState() => _PickPageState();
}

class _PickPageState extends State<_PickPage> {
  final _q = TextEditingController();

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(title: Text(widget.title)),
    body: Loader<List<_Found>>(
      watch: _q.text,
      load: () => widget.find(_q.text.trim()),
      builder: (context, rows) => PageList(
        maxWidth: 560,
        children: [
          SearchField(
            controller: _q,
            hint: widget.hint,
            autofocus: true,
            onChanged: (_) => setState(() {}),
          ),
          for (final r in rows.take(30))
            ListTile(
              contentPadding: const EdgeInsets.symmetric(horizontal: 4),
              title: Text(r.name),
              subtitle: r.detail.isEmpty
                  ? null
                  : Text(r.detail, style: context.small),
              onTap: () => Navigator.pop(context, r.id),
            ),
        ],
      ),
    ),
  );
}
