import 'package:material_ui/material_ui.dart';

import '../library/pick_grocery.dart';
import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// What is being made: a recipe, or a dish built from ingredients.
typedef Made = ({String kind, String id});

/// "Ändra ingredienser": the lines for the portions eaten, each to be changed, swapped
/// or left out for one log entry. `picks` is the core's text, only passed on.
class EntryLinesList extends StatelessWidget {
  const EntryLinesList({
    super.key,
    required this.made,
    required this.eaten,
    required this.picks,
    required this.onPicks,
  });

  final Made made;
  final double eaten;
  final String? picks;
  final ValueChanged<String?> onPicks;

  Future<void> _add(BuildContext context) async {
    final id = await pickGrocery(context, title: context.l10n.addIngredient);
    if (id == null || !context.mounted) return;
    await openLine(
      context,
      made: made,
      eaten: eaten,
      picks: picks,
      grocery: id,
      onPicks: onPicks,
    );
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<EntryLines>(
      watch: (eaten, picks),
      load: () => core.entryLines(
        kind: made.kind,
        id: made.id,
        eaten: eaten,
        picks: picks,
      ),
      builder: (context, v) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(l.changeHelp, style: context.small),
          const SizedBox(height: 4),
          for (final x in v.lines)
            _Row(
              x,
              onTap: () => openLine(
                context,
                made: made,
                eaten: eaten,
                picks: picks,
                at: x.at,
                onPicks: onPicks,
              ),
            ),
          Wrap(
            spacing: 4,
            children: [
              TextButton.icon(
                onPressed: () => _add(context),
                icon: const Icon(Icons.add),
                label: Text(l.addIngredient),
              ),
              if (v.changed)
                TextButton.icon(
                  onPressed: () async =>
                      onPicks(await core.resetLine(picks: picks)),
                  icon: const Icon(Icons.undo),
                  label: Text(l.asRecipe),
                ),
            ],
          ),
          const SizedBox(height: 10),
        ],
      ),
    );
  }
}

class _Row extends StatelessWidget {
  const _Row(this.x, {required this.onTap});
  final EntryLine x;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final removed = x.status == 'removed';
    return MergeSemantics(
      child: InkWell(
        borderRadius: BorderRadius.circular(8),
        onTap: onTap,
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 8),
          child: Row(
            children: [
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      x.name,
                      style: TextStyle(
                        color: removed ? context.frisk.muted : null,
                        decoration: removed ? TextDecoration.lineThrough : null,
                        fontWeight: x.changed && !removed
                            ? FontWeight.w700
                            : null,
                      ),
                    ),
                    Text(
                      [
                        if (removed) l.leftOut,
                        if (x.amount.isNotEmpty) x.amount,
                        if (x.status == 'not_counted') l.notCounted,
                        if (x.status == 'no_amount') l.noAmount,
                        if (x.changed && !removed) l.changed,
                      ].join(' · '),
                      style: context.small,
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 12),
              if (x.kcal != null)
                Text(l.kcalValue(n0(x.kcal!)), style: context.small),
              Icon(Icons.chevron_right, color: context.frisk.muted),
            ],
          ),
        ),
      ),
    );
  }
}

/// One line: what it is made with and, unless only choosing (a recipe's page), how
/// much. `at` null adds `grocery`. Every change comes back through `onPicks`.
Future<void> openLine(
  BuildContext context, {
  required Made made,
  required double eaten,
  required String? picks,
  required ValueChanged<String?> onPicks,
  int? at,
  String? grocery,
  bool choosing = false,
}) => showAppSheet<void>(
  context,
  (_) => _LineSheet(
    made: made,
    eaten: eaten,
    picks: picks,
    onPicks: onPicks,
    at: at,
    grocery: grocery,
    choosing: choosing,
  ),
);

class _LineSheet extends StatefulWidget {
  const _LineSheet({
    required this.made,
    required this.eaten,
    required this.picks,
    required this.onPicks,
    required this.at,
    required this.grocery,
    required this.choosing,
  });

  final Made made;
  final double eaten;
  final String? picks;
  final ValueChanged<String?> onPicks;
  final int? at;
  final String? grocery;
  final bool choosing;

  @override
  State<_LineSheet> createState() => _LineSheetState();
}

class _LineSheetState extends State<_LineSheet> {
  final _amount = TextEditingController();
  late String? _picks = widget.picks;
  LineDraft? _d;
  String _unit = 'g';

  /// The amount, unit or ingredient here isn't in `_picks` yet.
  bool _touched = false;
  String? _error;

  @override
  void initState() {
    super.initState();
    _touched = widget.at == null;
    _load(widget.grocery);
  }

  @override
  void dispose() {
    _amount.dispose();
    super.dispose();
  }

  Future<void> _load(String? grocery) async {
    try {
      final d = await core.lineDraft(
        kind: widget.made.kind,
        id: widget.made.id,
        eaten: widget.eaten,
        picks: _picks,
        at: widget.at,
        grocery: grocery,
      );
      if (!mounted) return;
      setState(() {
        _d = d;
        _unit = d.unit;
        _amount.text = d.amount == null ? '' : numText(d.amount!);
      });
    } catch (e) {
      _failed(e);
    }
  }

  void _failed(Object e) {
    if (!mounted) return;
    say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    Navigator.pop(context);
  }

  void _give(String? picks) {
    _picks = picks;
    widget.onPicks(picks);
  }

  /// What is typed, into the picks. False: it can't be used (and why is said).
  Future<bool> _commit() async {
    final d = _d!;
    if (!_touched || d.groceryId == null) return true;
    final n = core.readNumber(text: _amount.text);
    try {
      if (n == null) throw Exception('bad data: amount');
      _give(
        await core.setLine(
          kind: widget.made.kind,
          id: widget.made.id,
          eaten: widget.eaten,
          picks: _picks,
          at: widget.at,
          grocery: d.groceryId!,
          amount: n,
          unit: _unit,
        ),
      );
      _touched = false;
      return true;
    } catch (e) {
      if (mounted) {
        setState(() => _error = problem(context.l10n, e));
      }
      return false;
    }
  }

  Future<void> _done() async {
    if (await _commit() && mounted) Navigator.pop(context);
  }

  Future<void> _choose(LineChoice c) async {
    // an alternative brings its own amount; a kind keeps what was typed
    if (c.key.startsWith('kind:') && !await _commit()) return;
    try {
      _give(
        await core.pickLine(
          kind: widget.made.kind,
          id: widget.made.id,
          picks: _picks,
          at: widget.at!,
          key: c.key,
        ),
      );
    } catch (e) {
      return _failed(e);
    }
    if (!mounted) return;
    if (widget.choosing) return Navigator.pop(context);
    _touched = false;
    await _load(null);
  }

  Future<void> _swap() async {
    final id = await pickGrocery(context, title: context.l10n.swapIngredient);
    if (id == null || !mounted) return;
    _touched = true;
    await _load(id);
  }

  Future<void> _run(Future<String?> Function() f) async {
    try {
      _give(await f());
      if (mounted) Navigator.pop(context);
    } catch (e) {
      _failed(e);
    }
  }

  Widget _chips(List<LineChoice> choices) => Wrap(
    spacing: 8,
    runSpacing: 4,
    children: [
      for (final c in choices)
        ChoiceChip(
          label: Text(c.name),
          selected: c.selected,
          showCheckmark: false,
          onSelected: (_) => _choose(c),
        ),
    ],
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final d = _d;
    if (d == null) return const SizedBox(height: 120);
    final at = widget.at;
    return SingleChildScrollView(
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(d.name, style: context.text.titleLarge),
          if (d.alternatives.isNotEmpty) ...[
            Heading(l.recipeOffers),
            _chips(d.alternatives),
          ],
          if (d.kinds.isNotEmpty) ...[Heading(l.kinds), _chips(d.kinds)],
          if (!widget.choosing) ...[
            const SizedBox(height: 14),
            if (d.groceryId != null) ...[
              NumberField(
                controller: _amount,
                label: l.amount,
                onChanged: (_) => setState(() {
                  _touched = true;
                  _error = null;
                }),
              ),
              if (_error != null)
                Padding(
                  padding: const EdgeInsets.only(top: 6),
                  child: Text(
                    _error!,
                    style: TextStyle(color: context.colors.error),
                  ),
                ),
              const SizedBox(height: 10),
              Wrap(
                spacing: 8,
                runSpacing: 4,
                children: [
                  for (final u in d.units)
                    ChoiceChip(
                      label: Text(core.unitName(unit: u)),
                      selected: u == _unit,
                      showCheckmark: false,
                      onSelected: (_) => setState(() {
                        _unit = u;
                        _touched = true;
                      }),
                    ),
                ],
              ),
            ] else
              Text(l.lineIsText, style: context.small),
            const SizedBox(height: 16),
            FilledButton(
              onPressed: _done,
              child: Text(at == null ? l.add : l.ready),
            ),
            const SizedBox(height: 4),
            Wrap(
              alignment: WrapAlignment.center,
              children: [
                TextButton.icon(
                  onPressed: _swap,
                  icon: const Icon(Icons.swap_horiz),
                  label: Text(l.swapIngredient),
                ),
                if (at != null && !d.removed)
                  TextButton.icon(
                    onPressed: () => _run(
                      () => core.dropLine(
                        kind: widget.made.kind,
                        id: widget.made.id,
                        picks: _picks,
                        at: at,
                      ),
                    ),
                    icon: const Icon(Icons.remove_circle_outline),
                    label: Text(l.leaveOut),
                  ),
                if (at != null && d.changed)
                  TextButton.icon(
                    onPressed: () =>
                        _run(() => core.resetLine(picks: _picks, at: at)),
                    icon: const Icon(Icons.undo),
                    label: Text(l.asRecipe),
                  ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}
