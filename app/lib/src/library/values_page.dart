import 'package:material_ui/material_ui.dart';

import '../products/products.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// Finds a food in Livsmedelsverket's database, which the app carries: its number.
Future<int?> pickLmvFood(BuildContext context, {String q = ''}) =>
    Navigator.push<int>(
      context,
      MaterialPageRoute(builder: (_) => _LmvPage(q)),
    );

class _LmvPage extends StatefulWidget {
  const _LmvPage(this.q);
  final String q;

  @override
  State<_LmvPage> createState() => _LmvPageState();
}

class _LmvPageState extends State<_LmvPage> {
  late final _q = TextEditingController(text: widget.q);

  @override
  void dispose() {
    _q.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    return Scaffold(
      appBar: AppBar(title: Text(l.lmvTitle)),
      body: Loader<List<LmvFood>>(
        watch: q,
        load: () => core.lmvSearch(q: q),
        builder: (context, foods) => PageList(
          maxWidth: 560,
          children: [
            SearchField(
              controller: _q,
              hint: l.lmvSearch,
              autofocus: true,
              onChanged: (_) => setState(() {}),
            ),
            if (foods.isEmpty)
              Empty(
                icon: q.isEmpty ? Icons.eco_outlined : Icons.search_off,
                title: q.isEmpty ? l.lmvHelp : l.nothingFound(q),
                help: q.isEmpty ? l.lmvCredit : l.lmvNone,
              ),
            for (final f in foods)
              ListTile(
                contentPadding: const EdgeInsets.symmetric(horizontal: 4),
                title: Text(f.name),
                trailing: f.kcal == null
                    ? null
                    : Text(l.per100(n0(f.kcal!)), style: context.small),
                onTap: () => Navigator.pop(context, f.nr),
              ),
          ],
        ),
      ),
    );
  }
}

/// Finds values at Livsmedelsverket and shows what they would change.
Future<void> valuesFromLmv(BuildContext context, String id, String name) async {
  final nr = await pickLmvFood(context, q: name);
  if (nr != null && context.mounted) await offerLmv(context, id, nr);
}

Future<void> offerLmv(BuildContext context, String id, int nr) =>
    _offer(context, id, () => core.offerLmv(id: id, nr: nr));

/// The same with what Open Food Facts says about a barcode.
Future<void> offerProduct(BuildContext context, String id, String code) =>
    _offer(context, id, () async {
      final String? answer;
      try {
        answer = await fetchText(core.productUrl(code: code));
      } catch (_) {
        throw const _Offline();
      }
      return answer == null
          ? null
          : core.offerProduct(id: id, code: code, answer: answer);
    });

class _Offline implements Exception {
  const _Offline();
}

Future<void> _offer(
  BuildContext context,
  String id,
  Future<ValuesOffer?> Function() load,
) async {
  final l = context.l10n;
  final messenger = ScaffoldMessenger.of(context);
  final ValuesOffer? offer;
  try {
    offer = await load();
  } catch (e) {
    say(messenger, e is _Offline ? l.prodBusy : problem(l, e));
    return;
  }
  if (offer == null) return say(messenger, l.offerNone);
  if (!context.mounted) return;
  await Navigator.push<void>(
    context,
    MaterialPageRoute(
      fullscreenDialog: true,
      builder: (_) => _OfferPage(id, offer!),
    ),
  );
}

/// Exactly what would change, before it does.
class _OfferPage extends StatelessWidget {
  const _OfferPage(this.id, this.offer);
  final String id;
  final ValuesOffer offer;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final byHand = offer.changes.where((c) => c.byHand);
    return Scaffold(
      appBar: AppBar(
        title: Text(l.offerTitle),
        actions: [
          Padding(
            padding: const EdgeInsets.only(right: 12),
            child: FilledButton(
              onPressed: () async {
                if (await change(
                      context,
                      () => core.takeValues(id: id, offer: offer),
                    ) &&
                    context.mounted) {
                  Navigator.pop(context);
                }
              },
              child: Text(l.offerUse),
            ),
          ),
        ],
      ),
      body: PageList(
        maxWidth: 560,
        children: [
          Text(
            offer.lmvId != null ? l.fromLmv(offer.name) : l.fromOff(offer.name),
            style: context.text.titleMedium,
          ),
          const SizedBox(height: 4),
          Text(
            offer.changes.isEmpty ? l.offerSame : l.offerHelp,
            style: context.small,
          ),
          if (byHand.isNotEmpty || offer.endsParts) ...[
            const SizedBox(height: 12),
            Panel(
              child: Text(
                [
                  if (byHand.isNotEmpty)
                    l.offerByHand(
                      byHand.map((c) => c.name.toLowerCase()).join(', '),
                    ),
                  if (offer.endsParts) l.offerEndsParts,
                ].join('\n'),
              ),
            ),
          ],
          const SizedBox(height: 12),
          for (final c in offer.changes)
            MergeSemantics(
              child: Container(
                padding: const EdgeInsets.symmetric(vertical: 8),
                decoration: BoxDecoration(
                  border: Border(bottom: BorderSide(color: context.frisk.line)),
                ),
                child: Row(
                  children: [
                    Expanded(flex: 3, child: Text(c.name)),
                    Expanded(
                      flex: 2,
                      child: Text(
                        c.from,
                        style: context.small,
                        textAlign: TextAlign.end,
                      ),
                    ),
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 8),
                      child: Icon(
                        Icons.arrow_forward,
                        size: 16,
                        color: context.frisk.muted,
                      ),
                    ),
                    Expanded(
                      flex: 2,
                      child: Text(
                        c.to,
                        style: context.text.labelLarge,
                        textAlign: TextAlign.end,
                      ),
                    ),
                  ],
                ),
              ),
            ),
        ],
      ),
    );
  }
}
