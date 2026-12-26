import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../ui/widgets.dart';

typedef Found = ({String id, String name, String detail, String value});

/// Finds one of the library's ingredients (not `without`): its id, or null.
Future<String?> pickGrocery(
  BuildContext context, {
  required String title,
  String? without,
}) => pickOne(
  context,
  title: title,
  hint: context.l10n.librarySearch,
  find: (q) async => [
    for (final g in q.isEmpty ? const [] : await core.library_(q: q))
      if (g.id != without)
        (id: g.id, name: g.name, detail: g.detail, value: ''),
  ],
);

/// Finds one of our recipes: its id, or null.
Future<String?> pickRecipe(BuildContext context, {required String title}) =>
    pickOne(
      context,
      title: title,
      hint: context.l10n.recipeSearch,
      find: (q) async => [
        for (final r in await core.recipes(q: q))
          (id: r.id, name: r.title, detail: r.tags.join(' · '), value: ''),
      ],
    );

/// Searches for something in a sheet and gives the one tapped. `none`: what to say when
/// nothing is found, and when nothing is asked for yet. `last`: something under what is found.
Future<String?> pickOne(
  BuildContext context, {
  required String title,
  required String hint,
  required Future<List<Found>> Function(String q) find,
  String q = '',
  Widget Function(BuildContext context, String q)? none,
  Widget Function(BuildContext context, String q)? last,
  bool autofocus = true,
}) => showAppSheet<String>(
  context,
  (_) => _Pick(hint, find, q, none, last, autofocus),
  title: title,
  scroll: false,
  tall: true,
);

class _Pick extends StatefulWidget {
  const _Pick(
    this.hint,
    this.find,
    this.q,
    this.none,
    this.last,
    this.autofocus,
  );
  final String hint, q;
  final Future<List<Found>> Function(String q) find;
  final Widget Function(BuildContext, String)? none, last;
  final bool autofocus;

  @override
  State<_Pick> createState() => _PickState();
}

class _PickState extends State<_Pick> {
  late final _q = TextEditingController(text: widget.q);

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final q = _q.text.trim();
    return Loader<List<Found>>(
      watch: q,
      load: () => widget.find(q),
      builder: (context, rows) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          SearchField(
            controller: _q,
            hint: widget.hint,
            autofocus: widget.autofocus,
            onChanged: (_) => setState(() {}),
          ),
          const SizedBox(height: 10),
          Expanded(
            child: ListView(
              keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
              children: [
                if (rows.isEmpty)
                  widget.none?.call(context, q) ??
                      (q.isEmpty
                          ? const SizedBox.shrink()
                          : Text(
                              context.l10n.nothingFound(q),
                              style: context.small,
                            )),
                for (final r in rows.take(40))
                  Hit(
                    title: r.name,
                    detail: r.detail,
                    value: r.value,
                    onTap: () => Navigator.pop(context, r.id),
                  ),
                ?widget.last?.call(context, q),
              ],
            ),
          ),
        ],
      ),
    );
  }
}
