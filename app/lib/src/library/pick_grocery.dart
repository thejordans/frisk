import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// Finds one of the library's ingredients: its id, or null.
Future<String?> pickGrocery(BuildContext context, {required String title}) =>
    Navigator.push<String>(
      context,
      MaterialPageRoute(builder: (_) => _PickGrocery(title)),
    );

class _PickGrocery extends StatefulWidget {
  const _PickGrocery(this.title);
  final String title;

  @override
  State<_PickGrocery> createState() => _PickGroceryState();
}

class _PickGroceryState extends State<_PickGrocery> {
  final _q = TextEditingController();

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(title: Text(widget.title)),
      body: Loader<List<GroceryRow>>(
        watch: _q.text,
        load: () async =>
            _q.text.trim().isEmpty ? const [] : await core.library_(q: _q.text),
        builder: (context, rows) => PageList(
          maxWidth: 560,
          children: [
            SearchField(
              controller: _q,
              hint: l.librarySearch,
              autofocus: true,
              onChanged: (_) => setState(() {}),
            ),
            for (final g in rows.take(30))
              ListTile(
                contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                title: Text(g.name),
                subtitle: Text(g.detail, style: context.small),
                onTap: () => Navigator.pop(context, g.id),
              ),
          ],
        ),
      ),
    );
  }
}
