import 'dart:convert';
import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../library/grocery_editor.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'scanner_page.dart';

/// Asks a web address; null when the answer is "no such thing". Throws when there
/// is no answer. The integration test puts its own here.
Future<String?> Function(String url) fetchText = _fetch;

Future<String?> _fetch(String url) async {
  // who is asking, as Open Food Facts wants to know
  final client = HttpClient()
    ..userAgent = 'Frisk/0.1 (https://github.com/thejordans/frisk)'
    ..connectionTimeout = const Duration(seconds: 8);
  try {
    final request = await client.getUrl(Uri.parse(url));
    final answer = await request.close().timeout(const Duration(seconds: 12));
    final text = await answer
        .transform(utf8.decoder)
        .join()
        .timeout(const Duration(seconds: 12));
    if (answer.statusCode == 404) return null;
    if (answer.statusCode != 200) {
      throw HttpException('HTTP ${answer.statusCode}');
    }
    return text;
  } finally {
    client.close(force: true);
  }
}

/// Reads a barcode and finds what it is: in the library, else in Open Food Facts
/// (then added), else typed in or linked. Returns the library entry's id.
Future<String?> scanProduct(BuildContext context) async {
  final hit = await _scan(context);
  if (hit == null || !context.mounted) return null;
  return hit.groceryId ?? await _add(context, hit.code);
}

/// Messages from the page before ("Loggat till …") would lie over the digits.
Future<BarcodeHit?> _scan(BuildContext context) {
  ScaffoldMessenger.of(context).clearSnackBars();
  return Navigator.push<BarcodeHit>(
    context,
    MaterialPageRoute(
      fullscreenDialog: true,
      builder: (_) => const ScannerPage(),
    ),
  );
}

/// Reads a barcode for an ingredient we have.
Future<void> addBarcode(BuildContext context, String grocery) async {
  final l = context.l10n;
  final hit = await _scan(context);
  if (hit == null || !context.mounted || hit.groceryId == grocery) return;
  if (hit.groceryId != null &&
      !await confirm(context, l.moveBarcode, yes: l.move)) {
    return;
  }
  if (!context.mounted) return;
  await change(
    context,
    () => core.linkBarcode(code: hit.code, grocery: grocery),
  );
}

/// A code we don't have: its product from Open Food Facts as a filled-in form.
Future<String?> _add(BuildContext context, String code) async {
  final l = context.l10n;
  final navigator = Navigator.of(context);
  GroceryDraft? draft;
  var offline = false;
  var waiting = true;
  // a word while looking, which can be left
  showDialog<void>(
    context: context,
    builder: (context) => AlertDialog(
      content: Row(
        children: [
          const CircularProgressIndicator(),
          const SizedBox(width: 20),
          Expanded(child: Text(l.prodLooking)),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
      ],
    ),
  ).then((_) => waiting = false);
  try {
    final answer = await fetchText(core.productUrl(code: code));
    if (answer != null) {
      draft = await core.productDraft(code: code, answer: answer);
    }
  } catch (_) {
    offline = true;
  }
  if (!waiting || !context.mounted) return null; // left meanwhile
  navigator.pop();
  if (draft != null) return openGroceryEditor(context, null, draft: draft);

  final what = await showDialog<String>(
    context: context,
    builder: (context) => AlertDialog(
      title: Text(offline ? l.prodOffline : l.prodUnknown),
      content: Text(offline ? l.prodOfflineHelp : l.prodUnknownHelp(code)),
      actionsOverflowButtonSpacing: 4,
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(l.cancel),
        ),
        TextButton(
          onPressed: () => Navigator.pop(context, 'link'),
          child: Text(l.prodLink),
        ),
        FilledButton(
          onPressed: () => Navigator.pop(context, 'own'),
          child: Text(l.prodOwn),
        ),
      ],
    ),
  );
  if (what == null || !context.mounted) return null;
  if (what == 'own') {
    final own = await core.ownProductDraft(code: code);
    if (!context.mounted) return null;
    return openGroceryEditor(context, null, draft: own);
  }
  final id = await Navigator.push<String>(
    context,
    MaterialPageRoute(builder: (_) => const _PickGrocery()),
  );
  if (id == null || !context.mounted) return null;
  final ok = await change(
    context,
    () => core.linkBarcode(code: code, grocery: id),
  );
  return ok ? id : null;
}

/// Finds a product by name in Open Food Facts and adds it (or finds it here).
Future<String?> searchProducts(BuildContext context, String q) async {
  final code = await Navigator.push<String>(
    context,
    MaterialPageRoute(builder: (_) => _ShopSearch(q)),
  );
  if (code == null || !context.mounted) return null;
  final hit = await core.findBarcode(typed: code);
  if (!context.mounted) return null;
  return hit.groceryId ?? await _add(context, hit.code);
}

/// The last row of a search: looking among what the shops sell.
class ShopSearchTile extends StatelessWidget {
  const ShopSearchTile({super.key, required this.q, required this.onTap});
  final String q;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => ListTile(
    contentPadding: const EdgeInsets.symmetric(horizontal: 4),
    leading: Icon(Icons.travel_explore, color: context.colors.primary),
    title: Text(context.l10n.prodSearchFor(q)),
    onTap: onTap,
  );
}

/// Searches on submit, not while typing: Open Food Facts asks for few questions.
class _ShopSearch extends StatefulWidget {
  const _ShopSearch(this.q);
  final String q;

  @override
  State<_ShopSearch> createState() => _ShopSearchState();
}

class _ShopSearchState extends State<_ShopSearch> {
  late final _q = TextEditingController(text: widget.q);
  late Future<List<ProductHit>> _hits = _search();

  Future<List<ProductHit>> _search() async {
    final q = _q.text.trim();
    if (q.isEmpty) return const [];
    return core.productHits(
      answer: await fetchText(core.productSearchUrl(q: q)) ?? '',
    );
  }

  void _again() => setState(() => _hits = _search());

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Scaffold(
      appBar: AppBar(title: Text(l.prodSearch)),
      body: FutureBuilder(
        future: _hits,
        builder: (context, s) => PageList(
          maxWidth: 560,
          children: [
            TextField(
              controller: _q,
              textInputAction: TextInputAction.search,
              onSubmitted: (_) => _again(),
              decoration: InputDecoration(
                suffixIcon: IconButton(
                  icon: const Icon(Icons.search),
                  tooltip: l.lookUp,
                  onPressed: _again,
                ),
              ),
            ),
            if (s.connectionState != ConnectionState.done)
              const Padding(
                padding: EdgeInsets.all(40),
                child: Center(child: CircularProgressIndicator()),
              )
            else if (s.hasError)
              Empty(
                icon: Icons.cloud_off_outlined,
                title: l.prodOffline,
                help: l.prodBusy,
                action: OutlinedButton(
                  onPressed: _again,
                  child: Text(l.tryAgain),
                ),
              )
            else if (s.data!.isEmpty)
              Empty(
                icon: Icons.search_off,
                title: l.nothingFound(_q.text.trim()),
              )
            else
              for (final h in s.data!)
                ListTile(
                  contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                  title: Text(h.name),
                  subtitle: h.size.isEmpty
                      ? null
                      : Text(h.size, style: context.small),
                  trailing: h.kcal == null
                      ? null
                      : Text(l.per100(n0(h.kcal!)), style: context.small),
                  onTap: () => Navigator.pop(context, h.code),
                ),
          ],
        ),
      ),
    );
  }
}

/// Picks one of our own ingredients (for a code nobody knows: loose goods).
class _PickGrocery extends StatefulWidget {
  const _PickGrocery();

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
      appBar: AppBar(title: Text(l.prodLink)),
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
