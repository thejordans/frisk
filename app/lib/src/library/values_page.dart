import 'package:material_ui/material_ui.dart';

import '../products/products.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'pick_grocery.dart';

/// Finds a food in Livsmedelsverket's database, which the app carries: its number.
Future<int?> pickLmvFood(BuildContext context, {String q = ''}) async {
  final nr = await pickOne(
    context,
    title: context.l10n.lmvTitle,
    hint: context.l10n.lmvSearch,
    q: q,
    find: (q) async => [
      for (final f in await core.lmvSearch(q: q))
        (
          id: '${f.nr}',
          name: f.name,
          detail: '',
          value: f.kcal == null || !context.mounted
              ? ''
              : context.l10n.per100(n0(f.kcal!)),
        ),
    ],
    none: (context, q) => Empty(
      icon: q.isEmpty ? Ic.leaf : Ic.search,
      title: q.isEmpty ? context.l10n.lmvHelp : context.l10n.nothingFound(q),
      help: q.isEmpty ? context.l10n.lmvCredit : context.l10n.lmvNone,
    ),
  );
  return nr == null ? null : int.parse(nr);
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
  await showAppSheet<void>(
    context,
    (_) => _Offer(id, offer!),
    title: l.offerTitle,
  );
}

/// Exactly what would change, before it does.
class _Offer extends StatelessWidget {
  const _Offer(this.id, this.offer);
  final String id;
  final ValuesOffer offer;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final byHand = offer.changes.where((c) => c.byHand);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(
          offer.lmvId != null ? l.fromLmv(offer.name) : l.fromOff(offer.name),
          style: context.text.labelLarge,
        ),
        const SizedBox(height: 4),
        Text(
          offer.changes.isEmpty ? l.offerSame : l.offerHelp,
          style: context.small,
        ),
        if (byHand.isNotEmpty || offer.endsParts) ...[
          const SizedBox(height: 12),
          Notice(
            [
              if (byHand.isNotEmpty)
                l.offerByHand(
                  byHand.map((c) => c.name.toLowerCase()).join(', '),
                ),
              if (offer.endsParts) l.offerEndsParts,
            ].join('\n'),
          ),
        ],
        const SizedBox(height: 8),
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
                      Ic.arrowRight,
                      size: 16,
                      color: context.frisk.muted,
                    ),
                  ),
                  Expanded(
                    flex: 2,
                    child: Text(
                      c.to,
                      style: context.text.titleSmall!.copyWith(fontSize: 16),
                      textAlign: TextAlign.end,
                    ),
                  ),
                ],
              ),
            ),
          ),
        SheetActions(
          main: FilledButton(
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
    );
  }
}
