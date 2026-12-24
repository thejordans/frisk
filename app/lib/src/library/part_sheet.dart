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
    return Hit(
      title: part.name,
      detail: c == null
          ? ''
          : [c.amount, if (!c.counted) l.notCounted].join(' · '),
      value: c?.kcal == null ? '' : l.kcalValue(n0(c!.kcal!)),
      onTap: onTap,
    );
  }
}

/// How much of something is in a dish or an ingredient. `part` null: take it away.
Future<({PartDraft? part})?> editPart(
  BuildContext context,
  PartDraft p, {
  bool adding = false,
}) => showAppSheet(context, (_) => _PartForm(p, adding: adding), title: p.name);

class _PartForm extends StatefulWidget {
  const _PartForm(this.p, {required this.adding});
  final PartDraft p;
  final bool adding;

  @override
  State<_PartForm> createState() => _PartFormState();
}

class _PartFormState extends State<_PartForm> {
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
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        AmountRow(
          controller: _amount,
          label: p.recipeId != null ? l.portionsLabel : l.amount,
          onChanged: () => setState(() {}),
          onStep: (dir) => setState(
            () => _amount.text = core.stepAmount(
              text: _amount.text,
              unit: _unit,
              dir: dir,
            ),
          ),
          unit: _unit,
          units: [for (final u in p.units) (u, core.unitName(unit: u))],
          onUnit: (u) => setState(() => _unit = u),
        ),
        SheetActions(
          main: FilledButton(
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
          onRemove: widget.adding ? null : () => close(null),
        ),
      ],
    );
  }
}
