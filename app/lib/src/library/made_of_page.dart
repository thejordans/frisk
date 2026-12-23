import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/num_value.dart';
import '../ui/widgets.dart';
import 'part_sheet.dart';
import 'pick_grocery.dart';

/// What an ingredient is made of: its values are counted from that.
Future<void> openMadeOf(BuildContext context, String id) async {
  final MadeOf d;
  try {
    d = await core.madeOf(id: id);
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return;
  }
  if (!context.mounted) return;
  await Navigator.push<void>(
    context,
    MaterialPageRoute(fullscreenDialog: true, builder: (_) => _MadeOfPage(d)),
  );
}

class _MadeOfPage extends StatefulWidget {
  const _MadeOfPage(this.d);
  final MadeOf d;

  @override
  State<_MadeOfPage> createState() => _MadeOfPageState();
}

class _MadeOfPageState extends State<_MadeOfPage> {
  late List<PartDraft> _parts = widget.d.parts;
  late final _weight = NumValue(widget.d.weight);

  @override
  void dispose() {
    _weight.c.dispose();
    super.dispose();
  }

  bool get _changed =>
      !identical(_parts, widget.d.parts) ||
      _weight.c.text != numText(widget.d.weight);

  MadeOf _made(List<PartDraft> parts) => MadeOf(
    id: widget.d.id,
    name: widget.d.name,
    parts: parts,
    weight: _weight.value,
  );

  Future<void> _save(List<PartDraft> parts) async {
    if (!_weight.ok) {
      say(ScaffoldMessenger.of(context), context.l10n.errAmount);
      return;
    }
    if (await change(context, () => core.saveMadeOf(made: _made(parts))) &&
        mounted) {
      Navigator.pop(context);
    }
  }

  Future<void> _add() async {
    final id = await pickGrocery(context, title: context.l10n.addIngredient);
    if (id == null || !mounted) return;
    final p = await core.partDraft(grocery: id);
    if (!mounted) return;
    final done = await editPart(context, p, adding: true);
    if (done?.part != null) setState(() => _parts = [..._parts, done!.part!]);
  }

  Future<void> _open(int i) async {
    final done = await editPart(context, _parts[i]);
    if (done == null) return;
    setState(
      () => _parts = [..._parts.take(i), ?done.part, ..._parts.skip(i + 1)],
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return PopScope(
      canPop: false,
      onPopInvokedWithResult: (done, _) async {
        if (done) return;
        final navigator = Navigator.of(context);
        if (!_changed || await confirm(context, l.discard, yes: l.discardYes)) {
          navigator.pop();
        }
      },
      child: Scaffold(
        appBar: AppBar(
          title: Text(l.madeOf),
          actions: [
            Padding(
              padding: const EdgeInsets.only(right: 12),
              child: FilledButton(
                onPressed: _parts.isEmpty ? null : () => _save(_parts),
                child: Text(l.save),
              ),
            ),
          ],
        ),
        body: Loader<MadeOfCount>(
          watch: (_parts, _weight.value),
          load: () => core.countMadeOf(made: _made(_parts)),
          builder: (context, c) => PageList(
            maxWidth: 560,
            children: [
              Text(widget.d.name, style: context.text.headlineSmall),
              const SizedBox(height: 4),
              Text(l.madeOfHelp, style: context.small),
              const SizedBox(height: 8),
              // while it is counted again there may be fewer counts than parts
              for (final (i, p) in _parts.indexed)
                PartTile(
                  p,
                  i < c.parts.length ? c.parts[i] : null,
                  onTap: () => _open(i),
                ),
              Align(
                alignment: Alignment.centerLeft,
                child: TextButton.icon(
                  onPressed: _add,
                  icon: const Icon(Icons.add),
                  label: Text(l.addIngredient),
                ),
              ),
              const SizedBox(height: 12),
              NumberField(
                controller: _weight.c,
                label: l.finishedWeight,
                onChanged: (_) => setState(() {}),
              ),
              const SizedBox(height: 6),
              Text(
                [
                  if (c.grams != null) l.partsWeigh(n0(c.grams!)),
                  l.finishedWeightHelp,
                ].join(' '),
                style: context.small,
              ),
              const SizedBox(height: 20),
              if (_parts.isNotEmpty) ...[
                Semantics(
                  liveRegion: true,
                  child: Text(
                    c.kcal == null ? '–' : l.per100(n0(c.kcal!)),
                    style: context.text.headlineSmall,
                  ),
                ),
                Text(
                  c.kcal == null
                      ? l.errPartsValues
                      : '${l.protein} ${n0(c.protein)} g · ${l.carbs} ${n0(c.carbs)} g · ${l.fat} ${n0(c.fat)} g',
                  style: context.small,
                ),
              ],
              if (widget.d.parts.isNotEmpty) ...[
                const SizedBox(height: 20),
                Align(
                  alignment: Alignment.centerLeft,
                  child: TextButton(
                    onPressed: () async {
                      if (await confirm(
                        context,
                        l.stopParts,
                        help: l.stopPartsHelp,
                        yes: l.stopPartsYes,
                      )) {
                        await _save(const []);
                      }
                    },
                    child: Text(l.stopParts),
                  ),
                ),
              ],
            ],
          ),
        ),
      ),
    );
  }
}
