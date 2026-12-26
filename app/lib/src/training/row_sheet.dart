import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' show readNumber;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'exercise_editor.dart';
import 'pick_exercise.dart';
import 'trainer.dart';

/// Changes an exercise in a workout: how many sets, what to aim for, and the rest.
Future<RowDraft?> openRow(
  BuildContext context,
  RowDraft row, {
  required String mode,
  required List<String> ranges,
  required VoidCallback onRemove,
}) {
  final title = ValueNotifier(row.title);
  return showAppSheet<RowDraft>(
    context,
    (_) => _RowForm(row, mode, ranges, onRemove, title),
    live: title,
    width: 460,
    form: true,
  );
}

class _RowForm extends StatefulWidget {
  const _RowForm(this.row, this.mode, this.ranges, this.onRemove, this.title);
  final RowDraft row;
  final String mode;
  final List<String> ranges;
  final VoidCallback onRemove;
  final ValueNotifier<String> title;

  @override
  State<_RowForm> createState() => _RowFormState();
}

class _RowFormState extends State<_RowForm> {
  late RowDraft _r = widget.row;
  late final _aim = TextEditingController(text: _r.aim);
  late final _note = TextEditingController(text: _r.note);
  late final _weight = TextEditingController(text: numText(_r.weight));
  late int _sets = _r.sets;
  late int? _rest = _r.rest;
  late bool _sides = _r.sides;
  late String? _variant = _r.variant;
  String? _wrong;

  @override
  void dispose() {
    for (final c in [_aim, _note, _weight]) {
      c.dispose();
    }
    super.dispose();
  }

  RowDraft get _now => RowDraft(
    id: _r.id,
    exercise: _r.exercise,
    title: _r.title,
    sets: _sets,
    aim: _aim.text,
    rest: _rest,
    note: _note.text.trim(),
    variant: _variant,
    sides: _sides,
    weight: readNumber(text: _weight.text),
    count: _r.count,
    body: _r.body,
    variants: _r.variants,
    autoRest: _r.autoRest,
    detail: _r.detail,
  );

  /// Reads it again: how long the rest is goes by the reps.
  Future<void> _read() async {
    try {
      final r = await core.checkRow(row: _now, mode: widget.mode);
      if (mounted) setState(() => _r = r);
    } catch (_) {
      // half written
    }
  }

  Future<void> _swap() async {
    final id = await pickExercise(
      context,
      title: context.l10n.swapFor,
      near: _r.exercise,
    );
    if (id == null || !mounted) return;
    final r = await core.newRow(exercise: id, sets: _sets, mode: widget.mode);
    if (!mounted) return;
    setState(() {
      // the same row, with another exercise in it
      _r = RowDraft(
        id: _r.id,
        exercise: r.exercise,
        title: r.title,
        sets: r.sets,
        aim: r.aim,
        rest: r.rest,
        note: r.note,
        sides: r.sides,
        count: r.count,
        body: r.body,
        variants: r.variants,
        autoRest: r.autoRest,
        detail: r.detail,
      );
      _aim.text = r.aim;
      _weight.text = '';
      _rest = _variant = null;
      _sides = r.sides;
    });
    widget.title.value = r.title;
  }

  Future<void> _save() async {
    final l = context.l10n;
    try {
      final r = await core.checkRow(row: _now, mode: widget.mode);
      if (mounted) Navigator.pop(context, r);
    } catch (e) {
      if (mounted) setState(() => _wrong = problem(l, e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final bySets = widget.mode == 'sets';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (bySets) ...[
          Align(
            alignment: Alignment.centerLeft,
            child: Counter(
              value: '$_sets',
              label: l.sets,
              onLess: _sets > 1 ? () => setState(() => _sets--) : null,
              onMore: () => setState(() => _sets++),
            ),
          ),
          const SizedBox(height: 14),
        ],
        AimField(
          controller: _aim,
          count: _r.count,
          ranges: widget.ranges,
          label: switch (_r.count) {
            'time' => l.howLongSet,
            'distance' => l.howFar,
            _ => l.howManyReps,
          },
          onChanged: () {
            setState(() => _wrong = null);
            _read();
          },
        ),
        const SizedBox(height: 16),
        TextBox(controller: _note, label: l.rowNote, hint: l.rowNoteHint),
        if (_r.variants.isNotEmpty) ...[
          const SizedBox(height: 16),
          Field(
            l.variants,
            child: Chips(
              children: [
                for (final v in _r.variants)
                  Pick(
                    v,
                    on: _variant == v,
                    onTap: () =>
                        setState(() => _variant = _variant == v ? null : v),
                  ),
              ],
            ),
          ),
        ],
        const SizedBox(height: 10),
        Fold(
          title: l.restAndWeight,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 14,
            children: [
              if (bySets)
                Field(
                  l.rest,
                  child: Chips(
                    children: [
                      Pick(
                        l.byReps(mmss(_r.autoRest)),
                        on: _rest == null,
                        onTap: () => setState(() => _rest = null),
                      ),
                      for (final s in {0, 30, 60, 90, 120, 180, 240, ?_rest})
                        Pick(
                          s == 0 ? l.noRest : mmss(s),
                          on: _rest == s,
                          onTap: () => setState(() => _rest = s),
                        ),
                    ],
                  ),
                ),
              NumberField(
                controller: _weight,
                label: _r.body ? '${l.extraWeight} (kg)' : l.weightKg,
              ),
              Text(l.startWeightHelp, style: context.small),
              CheckRow(
                l.oneSide,
                on: _sides,
                onChanged: (on) => setState(() => _sides = on),
              ),
            ],
          ),
        ),
        Hit(
          accent: true,
          last: true,
          icon: Ic.swap,
          title: l.swapExercise,
          onTap: _swap,
        ),
        if (_wrong != null) ...[
          const SizedBox(height: 10),
          Notice(_wrong!, error: true),
        ],
        SheetActions(
          main: FilledButton(onPressed: _save, child: Text(l.save)),
          onRemove: () {
            Navigator.pop(context);
            widget.onRemove();
          },
        ),
      ],
    );
  }
}

/// Words in a workout: to tick off, or to do for a time.
Future<RowDraft?> openWords(
  BuildContext context,
  RowDraft? row, {
  VoidCallback? onRemove,
}) => showAppSheet<RowDraft>(
  context,
  (_) => _WordsForm(row, onRemove),
  title: context.l10n.ownWords,
  width: 440,
);

class _WordsForm extends StatefulWidget {
  const _WordsForm(this.row, this.onRemove);
  final RowDraft? row;
  final VoidCallback? onRemove;

  @override
  State<_WordsForm> createState() => _WordsFormState();
}

class _WordsFormState extends State<_WordsForm> {
  late final _text = TextEditingController(text: widget.row?.title);
  late final _time = TextEditingController(text: widget.row?.aim);
  String? _wrong;

  @override
  void dispose() {
    _text.dispose();
    _time.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    final l = context.l10n;
    try {
      final r = await core.checkRow(
        row: RowDraft(
          id: widget.row?.id,
          title: _text.text,
          sets: 1,
          aim: _time.text,
          note: '',
          sides: false,
          count: '',
          body: false,
          variants: const [],
          autoRest: 0,
          detail: '',
        ),
        mode: 'sets',
      );
      if (mounted) Navigator.pop(context, r);
    } catch (e) {
      if (mounted) setState(() => _wrong = problem(l, e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextBox(
          controller: _text,
          label: l.whatToDo,
          hint: l.whatToDoHint,
          autofocus: widget.row == null,
          onChanged: (_) => setState(() {}),
        ),
        const SizedBox(height: 16),
        TextBox(
          controller: _time,
          label: l.howLongOptional,
          help: l.howLongHelp,
          hint: '5 min',
          capitals: TextCapitalization.none,
          onChanged: (_) => setState(() => _wrong = null),
          onSubmitted: (_) => _save(),
        ),
        if (_wrong != null) ...[
          const SizedBox(height: 10),
          Notice(_wrong!, error: true),
        ],
        SheetActions(
          main: FilledButton(
            onPressed: _text.text.trim().isEmpty ? null : _save,
            child: Text(l.save),
          ),
          onRemove: widget.onRemove == null
              ? null
              : () {
                  Navigator.pop(context);
                  widget.onRemove!();
                },
        ),
      ],
    );
  }
}

/// How a part of a workout is done.
Future<BlockDraft?> openPart(
  BuildContext context,
  BlockDraft part, {
  required bool isNew,
  VoidCallback? onRemove,
}) => showAppSheet<BlockDraft>(
  context,
  (_) => _PartForm(part, onRemove),
  title: isNew ? context.l10n.addPart : context.l10n.editPart,
  width: 460,
  form: true,
);

class _PartForm extends StatefulWidget {
  const _PartForm(this.part, this.onRemove);
  final BlockDraft part;
  final VoidCallback? onRemove;

  @override
  State<_PartForm> createState() => _PartFormState();
}

class _PartFormState extends State<_PartForm> {
  BlockDraft get _p => widget.part;
  late final _name = TextEditingController(text: _p.name);
  late String _mode = _p.mode;
  late int _rounds = _p.rounds, _rest = _p.rest;
  late int _long = _p.mode == 'amrap' ? _p.seconds : 600;
  late int _often = _p.mode == 'every' ? _p.seconds : 60;
  late bool _flow = _p.flow;

  @override
  void dispose() {
    _name.dispose();
    super.dispose();
  }

  void _save() => Navigator.pop(
    context,
    BlockDraft(
      id: _p.id,
      name: _name.text.trim(),
      mode: _mode,
      rounds: _rounds,
      seconds: _mode == 'amrap' ? _long : _often,
      rest: _rest,
      flow: _flow,
      rows: _p.rows,
    ),
  );

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    Widget line(String name, Widget child) => Padding(
      padding: const EdgeInsets.only(top: 14),
      child: Row(
        children: [
          Expanded(child: Text(name)),
          child,
        ],
      ),
    );
    Widget rounds() => line(
      l.howManyRounds,
      Counter(
        value: '$_rounds',
        label: l.rounds.toLowerCase(),
        onLess: _rounds > 1 ? () => setState(() => _rounds--) : null,
        onMore: () => setState(() => _rounds++),
      ),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        TextBox(controller: _name, label: l.partName, hint: l.partNameHint),
        const SizedBox(height: 18),
        Field(
          l.howIsItDone,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 8,
            children: [
              for (final (k, name, help) in [
                ('sets', l.modeSets, l.modeSetsHelp),
                ('rounds', l.modeRounds, l.modeRoundsHelp),
                ('amrap', l.modeAmrap, l.modeAmrapHelp),
                ('every', l.modeEvery, l.modeEveryHelp),
              ])
                _Mode(
                  name,
                  help,
                  on: _mode == k,
                  onTap: () => setState(() => _mode = k),
                ),
            ],
          ),
        ),
        if (_mode == 'rounds' || _mode == 'every') rounds(),
        if (_mode == 'rounds')
          line(
            l.restBetweenRounds,
            Counter(
              value: mmss(_rest),
              label: '',
              onLess: _rest > 0
                  ? () => setState(() => _rest -= _rest > 60 ? 15 : 5)
                  : null,
              onMore: () => setState(() => _rest += _rest >= 60 ? 15 : 5),
            ),
          ),
        if (_mode == 'amrap')
          line(
            l.timeWord,
            Counter(
              value: '${_long ~/ 60}',
              label: 'min',
              onLess: _long > 60 ? () => setState(() => _long -= 60) : null,
              onMore: () => setState(() => _long += 60),
            ),
          ),
        if (_mode == 'every')
          line(
            l.newRoundEvery,
            Counter(
              value: mmss(_often),
              label: '',
              onLess: _often > 15 ? () => setState(() => _often -= 15) : null,
              onMore: () => setState(() => _often += 15),
            ),
          ),
        const SizedBox(height: 14),
        CheckRow(
          l.flowTitle,
          help: l.flowHelp,
          on: _flow,
          onChanged: (on) => setState(() => _flow = on),
        ),
        SheetActions(
          main: FilledButton(onPressed: _save, child: Text(l.save)),
          onRemove: widget.onRemove == null
              ? null
              : () {
                  Navigator.pop(context);
                  widget.onRemove!();
                },
        ),
      ],
    );
  }
}

/// One of the ways to do a part, and what it means.
class _Mode extends StatelessWidget {
  const _Mode(this.name, this.help, {required this.on, required this.onTap});
  final String name, help;
  final bool on;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: on,
    button: true,
    child: InkWell(
      borderRadius: radius,
      onTap: onTap,
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        decoration: BoxDecoration(
          color: on ? context.colors.primaryContainer : null,
          borderRadius: radius,
          border: Border.all(
            color: on ? context.colors.primary : context.frisk.line,
            width: 1.5,
          ),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              name,
              style: context.text.titleSmall!.copyWith(
                color: on ? context.colors.primary : null,
              ),
            ),
            Text(help, style: context.small),
          ],
        ),
      ),
    ),
  );
}
