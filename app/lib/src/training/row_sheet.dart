import 'package:material_ui/material_ui.dart';

import '../lists/item_sheet.dart' show Picked;
import '../rust/api/app.dart' show readNumber;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'exercise_editor.dart' show AimField;
import 'set_form.dart' show capital, stepWeightField;
import 'trainer.dart';

/// What the window is for.
enum RowUse { add, change, start }

/// An exercise as it is to be done: found (when there is no `row` yet), or only words; what
/// is counted, how much, the rest. As an ingredient of a recipe. `sets`: what a new one has when
/// nothing is known of it. Null: nothing changed; `onRemove` is called when it is to go.
Future<RowDraft?> openRow(
  BuildContext context, {
  RowDraft? row,
  required RowUse use,
  String mode = 'sets',
  int sets = 3,
  VoidCallback? onRemove,
}) async {
  final l = context.l10n;
  final ranges = (await core.exerciseChoices()).ranges;
  if (!context.mounted) return null;
  return showAppSheet<RowDraft>(
    context,
    (_) => _RowForm(row, use, mode, sets, ranges, onRemove),
    title: switch (use) {
      RowUse.add => l.addExercise,
      RowUse.start => row!.title,
      // which one it is stands under it
      RowUse.change => l.changeHow,
    },
    width: 460,
    form: true,
  );
}

class _RowForm extends StatefulWidget {
  const _RowForm(
    this.row,
    this.use,
    this.mode,
    this.sets,
    this.ranges,
    this.onRemove,
  );
  final RowDraft? row;
  final RowUse use;
  final String mode;
  final int sets;
  final List<String> ranges;
  final VoidCallback? onRemove;

  @override
  State<_RowForm> createState() => _RowFormState();
}

class _RowFormState extends State<_RowForm> {
  /// None: still looking for one.
  late RowDraft? _r = widget.row;
  late bool _searching = _r == null;
  final _q = TextEditingController();
  final _focus = FocusNode();
  List<ExerciseRow> _hits = const [];
  late final _title = TextEditingController(text: _r?.title);
  late final _aim = TextEditingController(text: _r?.aim);
  late final _note = TextEditingController(text: _r?.note);
  late final _weight = TextEditingController(text: numText(_r?.weight));
  String? _wrong;

  @override
  void initState() {
    super.initState();
    if (_searching) _search('');
  }

  @override
  void dispose() {
    for (final c in [_q, _title, _aim, _note, _weight]) {
      c.dispose();
    }
    _focus.dispose();
    super.dispose();
  }

  bool get _words => _r?.exercise == null && !(_r?.fresh ?? false);

  // ---------------------------------------------------------------- finding it

  Future<void> _search(String q) async {
    final hits = await core.findExercises(q: q.trim());
    if (mounted && _q.text == q) setState(() => _hits = hits);
  }

  /// What was found, or made of what was typed; in the place of what was there.
  Future<void> _take(Future<RowDraft> Function(int sets) make) async {
    final was = _r;
    try {
      final r = await make(was?.sets ?? widget.sets);
      if (!mounted) return;
      setState(() {
        _r = r.but(id: was?.id);
        _title.text = r.title;
        _aim.text = r.aim;
        _weight.text = numText(r.weight);
        _searching = false;
        _wrong = null;
      });
    } catch (e) {
      if (mounted) setState(() => _wrong = problem(context.l10n, e));
    }
  }

  void _exercise(String id) =>
      _take((sets) => core.newRow(exercise: id, sets: sets, mode: widget.mode));

  void _fresh(String name) =>
      _take((sets) => core.freshRow(name: name, sets: sets, mode: widget.mode));

  void _text(String words) => _take(
    (_) => core.checkRow(
      row: RowDraft(
        fresh: false,
        title: words,
        sets: 1,
        aim: '',
        note: '',
        sides: false,
        count: '',
        variants: const [],
        autoRest: 0,
        detail: '',
      ),
      mode: widget.mode,
    ),
  );

  void _again() {
    setState(() {
      _searching = true;
      _q.text = _r!.title;
      _q.selection = TextSelection(baseOffset: 0, extentOffset: _q.text.length);
    });
    _focus.requestFocus();
    _search(_q.text);
  }

  // ---------------------------------------------------------------- how it is done

  RowDraft get _now => _r!.but(
    title: _words || _r!.fresh ? _title.text : null,
    aim: _aim.text,
    note: _note.text.trim(),
    weight: () => readNumber(text: _weight.text),
  );

  void _set(RowDraft r) => setState(() {
    _r = r;
    _wrong = null;
  });

  /// Reads it again: how long the rest is goes by the reps.
  Future<void> _read() async {
    try {
      final r = await core.checkRow(row: _now, mode: widget.mode);
      if (mounted) setState(() => _r = r);
    } catch (_) {
      // half written
    }
  }

  Future<void> _count(String count) async {
    if (count == _r!.count) return;
    try {
      final r = await core.countRow(
        row: _now.but(aim: ''),
        count: count,
        mode: widget.mode,
      );
      if (!mounted) return;
      _aim.text = r.aim;
      _set(r);
    } catch (e) {
      if (mounted) setState(() => _wrong = problem(context.l10n, e));
    }
  }

  Future<void> _done() async {
    final l = context.l10n;
    try {
      final r = await core.checkRow(row: _now, mode: widget.mode);
      if (mounted) Navigator.pop(context, r);
    } catch (e) {
      if (mounted) setState(() => _wrong = problem(l, e));
    }
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: _searching ? _find(context) : _form(context),
  );

  List<Widget> _find(BuildContext context) {
    final l = context.l10n;
    final q = _q.text.trim();
    final there = _hits.any((h) => h.name.toLowerCase() == q.toLowerCase());
    return [
      TextBox(
        controller: _q,
        focusNode: _focus,
        autofocus: true,
        label: l.exerciseWord,
        hint: l.exerciseSearch,
        onChanged: _search,
        onSubmitted: (_) {
          if (q.isNotEmpty && _hits.isNotEmpty) _exercise(_hits.first.id);
        },
      ),
      const SizedBox(height: 8),
      // some to look through before anything is typed, fewer after
      for (final h in _hits.take(q.isEmpty ? 40 : 8))
        Hit(title: h.name, detail: h.detail, onTap: () => _exercise(h.id)),
      if (q.isNotEmpty) ...[
        if (!there)
          Hit(
            icon: Ic.plus,
            accent: true,
            title: l.newExerciseNamed(q),
            onTap: () => _fresh(q),
          ),
        Hit(icon: Ic.edit, title: l.textNamed(q), onTap: () => _text(q)),
      ],
      if (_wrong != null) Notice(_wrong!, error: true),
    ];
  }

  List<Widget> _form(BuildContext context) {
    final l = context.l10n;
    final r = _r!;
    const gap = SizedBox(height: 16);
    return [
      // what is started is what one came from
      if (widget.use != RowUse.start) ...[
        if (_words)
          Picked(
            icon: Ic.edit,
            title: l.justText,
            detail: l.textInWorkout,
            onChange: _again,
          )
        else if (r.fresh)
          Picked(
            icon: Ic.plus,
            title: l.newExercise,
            detail: l.newAmongExercises,
            onChange: _again,
          )
        else
          Picked(
            icon: Ic.dumbbell,
            title: r.title,
            detail: '',
            onChange: _again,
          ),
        gap,
      ],
      if (_words)
        ..._wordFields(l)
      else ...[
        if (r.fresh) ...[TextBox(controller: _title, label: l.fName), gap],
        ..._how(context, r),
      ],
      if (_wrong != null) ...[
        const SizedBox(height: 10),
        Notice(_wrong!, error: true),
      ],
      SheetActions(
        main: widget.use == RowUse.start
            ? FilledButton.icon(
                onPressed: _done,
                icon: const Icon(Ic.play),
                label: Text(l.start),
              )
            : FilledButton(
                onPressed: _done,
                child: Text(widget.use == RowUse.add ? l.add : l.save),
              ),
        onRemove: widget.onRemove == null
            ? null
            : () {
                Navigator.pop(context);
                widget.onRemove!();
              },
      ),
    ];
  }

  /// Words: to tick off, or to do for a time.
  List<Widget> _wordFields(L10n l) => [
    TextBox(
      controller: _title,
      label: l.whatToDo,
      hint: l.whatToDoHint,
      onChanged: (_) => setState(() => _wrong = null),
    ),
    const SizedBox(height: 16),
    TextBox(
      controller: _aim,
      label: l.howLongOptional,
      help: l.howLongHelp,
      hint: '5 min',
      capitals: TextCapitalization.none,
      onChanged: (_) => setState(() => _wrong = null),
      onSubmitted: (_) => _done(),
    ),
  ];

  List<Widget> _how(BuildContext context, RowDraft r) {
    final l = context.l10n;
    final bySets = widget.mode == 'sets';
    const gap = SizedBox(height: 16);
    return [
      Field(
        l.whatCounts,
        child: Chips(
          children: [
            for (final (k, name) in [
              ('reps', l.reps),
              ('time', l.timeWord),
              ('distance', l.distance),
            ])
              Pick(capital(name), on: r.count == k, onTap: () => _count(k)),
          ],
        ),
      ),
      gap,
      AimField(
        controller: _aim,
        count: r.count,
        ranges: widget.ranges,
        label: switch (r.count) {
          'time' => l.howLongSet,
          'distance' => l.howFar,
          _ => l.howManyReps,
        },
        onChanged: () {
          setState(() => _wrong = null);
          _read();
        },
      ),
      if (bySets) ...[
        gap,
        Align(
          alignment: Alignment.centerLeft,
          child: Counter(
            value: '${r.sets}',
            label: l.sets,
            onLess: r.sets > 1 ? () => _set(_now.but(sets: r.sets - 1)) : null,
            onMore: () => _set(_now.but(sets: r.sets + 1)),
          ),
        ),
      ],
      const SizedBox(height: 8),
      CheckRow(
        l.oneSide,
        on: r.sides,
        onChanged: (on) => _set(_now.but(sides: on)),
      ),
      if (r.variants.isNotEmpty) ...[
        const SizedBox(height: 8),
        Field(
          l.variants,
          child: Chips(
            children: [
              for (final v in r.variants)
                Pick(
                  v,
                  on: r.variant == v,
                  onTap: () =>
                      _set(_now.but(variant: () => r.variant == v ? null : v)),
                ),
            ],
          ),
        ),
      ],
      SizedBox(height: r.variants.isEmpty ? 8 : 16),
      TextBox(controller: _note, label: l.rowNote, hint: l.rowNoteHint),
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
                      l.byReps(mmss(r.autoRest)),
                      on: r.rest == null,
                      onTap: () => _set(_now.but(rest: () => null)),
                    ),
                    for (final s in {0, 30, 60, 90, 120, 180, 240, ?r.rest})
                      Pick(
                        s == 0 ? l.noRest : mmss(s),
                        on: r.rest == s,
                        onTap: () => _set(_now.but(rest: () => s)),
                      ),
                  ],
                ),
              ),
            AmountRow(
              controller: _weight,
              label: l.weight,
              units: const [(null, 'kg')],
              clearable: true,
              onChanged: () {},
              onStep: (d) => setState(() => stepWeightField(_weight, d)),
            ),
            Text(l.startWeightHelp, style: context.small),
          ],
        ),
      ),
    ];
  }
}

extension on RowDraft {
  RowDraft but({
    String? id,
    String? title,
    int? sets,
    String? aim,
    int? Function()? rest,
    String? note,
    String? Function()? variant,
    bool? sides,
    double? Function()? weight,
  }) => RowDraft(
    id: id ?? this.id,
    exercise: exercise,
    fresh: fresh,
    title: title ?? this.title,
    sets: sets ?? this.sets,
    aim: aim ?? this.aim,
    rest: rest == null ? this.rest : rest(),
    note: note ?? this.note,
    variant: variant == null ? this.variant : variant(),
    sides: sides ?? this.sides,
    weight: weight == null ? this.weight : weight(),
    count: count,
    variants: variants,
    autoRest: autoRest,
    detail: detail,
  );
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
