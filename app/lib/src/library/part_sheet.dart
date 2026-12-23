import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// A part of a dish or an ingredient: how much, and what it gives.
class PartTile extends StatelessWidget {
  const PartTile(this.part, this.count, {super.key, required this.onTap});
  final PartDraft part;
  final PartCount? count;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final c = count;
    return ListTile(
      contentPadding: const EdgeInsets.symmetric(horizontal: 4),
      title: Text(part.name),
      subtitle: c == null
          ? null
          : Text(
              [c.amount, if (!c.counted) l.notCounted].join(' · '),
              style: context.small,
            ),
      trailing: c?.kcal == null
          ? null
          : Text(l.kcalValue(n0(c!.kcal!)), style: context.small),
      onTap: onTap,
    );
  }
}

/// How much of something is in a dish or an ingredient. `part` null: take it away.
Future<({PartDraft? part})?> editPart(
  BuildContext context,
  PartDraft p, {
  bool adding = false,
}) => showAppSheet(context, (_) => _PartSheet(p, adding: adding));

class _PartSheet extends StatefulWidget {
  const _PartSheet(this.p, {required this.adding});
  final PartDraft p;
  final bool adding;

  @override
  State<_PartSheet> createState() => _PartSheetState();
}

class _PartSheetState extends State<_PartSheet> {
  late final _amount = TextEditingController(text: numText(widget.p.amount));
  late String? _unit = widget.p.unit;

  @override
  void dispose() {
    _amount.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final p = widget.p;
    final n = core.readNumber(text: _amount.text);
    void close(PartDraft? part) =>
        Navigator.pop<({PartDraft? part})>(context, (part: part));
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(p.name, style: context.text.titleLarge),
          const SizedBox(height: 14),
          NumberField(
            controller: _amount,
            label: p.recipeId != null ? l.portionsLabel : l.amount,
            autofocus: true,
            onChanged: (_) => setState(() {}),
          ),
          if (p.units.isNotEmpty) ...[
            const SizedBox(height: 10),
            Wrap(
              spacing: 8,
              runSpacing: 4,
              children: [
                for (final u in p.units)
                  ChoiceChip(
                    label: Text(core.unitName(unit: u)),
                    selected: u == _unit,
                    showCheckmark: false,
                    onSelected: (_) => setState(() => _unit = u),
                  ),
              ],
            ),
          ],
          const SizedBox(height: 16),
          FilledButton(
            onPressed: n == null || n <= 0
                ? null
                : () => close(
                    PartDraft(
                      groceryId: p.groceryId,
                      recipeId: p.recipeId,
                      name: p.name,
                      amount: n,
                      unit: _unit,
                      units: p.units,
                    ),
                  ),
            child: Text(widget.adding ? l.add : l.ready),
          ),
          if (!widget.adding)
            TextButton(onPressed: () => close(null), child: Text(l.remove)),
        ],
      ),
    );
  }
}
