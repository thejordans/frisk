import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../log/log_page.dart';
import '../rust/api/app.dart' show readNumber;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/awake.dart';
import '../ui/widgets.dart';
import 'exercise_page.dart';
import 'pick_exercise.dart';
import 'row_sheet.dart';
import 'set_form.dart';
import 'trainer.dart';

/// Opens the workout going on: over everything, the menu too.
Future<void> openTraining(BuildContext context) async {
  if (Trainer.instance.shown || Trainer.instance.now == null) return;
  Trainer.instance.shown = true;
  await pushFull<void>(context, (_) => const TrainPage());
  Trainer.instance.shown = false;
}

/// Doing a workout: one thing at a time, large enough to read from the floor and to hit
/// with shaking hands.
class TrainPage extends StatefulWidget {
  const TrainPage({super.key});

  @override
  State<TrainPage> createState() => _TrainPageState();
}

class _TrainPageState extends State<TrainPage> {
  final _it = Trainer.instance;

  /// Ended before all of it was done.
  bool _ending = false;

  @override
  void initState() {
    super.initState();
    Awake.on();
    _it.addListener(_stopped);
  }

  @override
  void dispose() {
    _it.removeListener(_stopped);
    Awake.off();
    super.dispose();
  }

  /// Stopped from the locked phone: then this page is about nothing, nor is a window over it.
  void _stopped() {
    final route = ModalRoute.of(context);
    if (_it.now != null || route == null || !route.isActive) return;
    Navigator.of(context)
      ..popUntil((r) => r == route)
      ..pop();
  }

  Future<void> _end(TrainingView v) async {
    final l = context.l10n;
    final navigator = Navigator.of(context);
    if (v.timer) {
      // nobody had said how many: now one knows
      final n = v.now;
      if (n != null && n.of == 0 && n.nr > 1) {
        say(ScaffoldMessenger.of(context), l.roundsDone(n.nr - 1));
      }
      return _throw(navigator);
    }
    final done = v.rows.any((r) => r.sets.any((s) => s.done));
    final save = await showAppSheet<bool>(
      context,
      (context) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(done ? l.endHelp : l.endHelpNothing),
          SheetActions(
            main: FilledButton(
              onPressed: () => Navigator.pop(context, done),
              child: Text(done ? l.endAndSave : l.throwIt),
            ),
            other: OutlinedButton(
              style: OutlinedButton.styleFrom(
                foregroundColor: done ? context.frisk.danger : null,
              ),
              onPressed: () => Navigator.pop(context, done ? false : null),
              child: Text(done ? l.throwIt : l.goOn),
            ),
          ),
        ],
      ),
      title: l.endTitle,
      width: 420,
    );
    if (save == null || !mounted) return;
    save ? setState(() => _ending = true) : await _throw(navigator);
  }

  Future<void> _throw(NavigatorState navigator) async {
    await core.throwTraining();
    navigator.pop();
    await _it.gone();
  }

  @override
  Widget build(BuildContext context) {
    // asked here: inside the page the keyboard has been taken account of
    final typing = MediaQuery.viewInsetsOf(context).bottom > 0;
    return Scaffold(
      resizeToAvoidBottomInset: true,
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 520),
            child: ListenableBuilder(
              listenable: _it,
              builder: (context, _) {
                final v = _it.now;
                if (v == null) return const SizedBox.shrink();
                final over =
                    _ending || (v.now == null && v.rows.isNotEmpty && !v.timer);
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    _Head(v, onEnd: () => _end(v)),
                    Expanded(
                      child: over
                          ? _Finish(
                              v,
                              onBack: _ending && v.now != null
                                  ? () => setState(() => _ending = false)
                                  : null,
                            )
                          : Padding(
                              padding: const EdgeInsets.fromLTRB(20, 0, 20, 14),
                              child: _body(context, v, typing),
                            ),
                    ),
                  ],
                );
              },
            ),
          ),
        ),
      ),
    );
  }

  /// `typing`: the keyboard is up, and needs the room.
  Widget _body(BuildContext context, TrainingView v, bool typing) {
    final n = v.now;
    if (n == null) return v.timer ? _TimeIsUp(v) : const _Nothing();
    return switch (v.clock?.kind) {
      'rest' => _Rest(v, n, typing),
      null => _Do(v, n, typing),
      _ => _Clock(v, n),
    };
  }
}

/// The set showing, of its row.
extension on TrainingView {
  TrainRow row(int group) => rows.firstWhere((r) => r.group == group);
  TrainSet set(int index) =>
      rows.expand((r) => r.sets).firstWhere((s) => s.index == index);
}

SetValues valuesOf(
  TrainSet s, {
  double? reps,
  double? meters,
  double? Function()? weight,
  bool? warm,
}) => SetValues(
  reps: reps ?? s.reps,
  seconds: s.seconds,
  meters: meters ?? s.meters,
  weight: weight == null ? s.weight : weight(),
  warm: warm ?? s.warm,
);

/// What it is and how long it has been; aside, the sound, and the way out. And how far one
/// has come: a piece for each row.
class _Head extends StatelessWidget {
  const _Head(this.v, {required this.onEnd});
  final TrainingView v;
  final VoidCallback onEnd;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final it = Trainer.instance;
    return Padding(
      padding: const EdgeInsets.fromLTRB(8, 8, 8, 6),
      child: Column(
        children: [
          Row(
            children: [
              IconButton(
                icon: const Icon(Ic.chevronDown),
                iconSize: 24,
                tooltip: l.putAside,
                onPressed: () => Navigator.maybePop(context),
              ),
              Expanded(
                child: Column(
                  children: [
                    Text(
                      v.title,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: context.text.titleSmall!.copyWith(fontSize: 16),
                    ),
                    if (!v.timer)
                      Beat(
                        (context, now) => Text(
                          mmss((now - v.started) / 1000),
                          style: context.even(context.small),
                        ),
                      ),
                  ],
                ),
              ),
              IconButton(
                icon: Icon(it.sound ? Ic.bell : Ic.bellOff),
                tooltip: it.sound ? l.soundOff : l.soundOn,
                onPressed: it.mute,
              ),
              IconButton(
                icon: const Icon(Ic.close),
                tooltip: l.endTitle,
                onPressed: onEnd,
              ),
            ],
          ),
          if (v.rows.length > 1)
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 6, 12, 0),
              child: ExcludeSemantics(
                child: Row(
                  spacing: 4,
                  children: [
                    for (final r in v.rows)
                      Expanded(
                        child: _Piece(
                          share:
                              r.sets.where((s) => s.done || s.skipped).length /
                              r.sets.length,
                          here: r.group == v.now?.group,
                        ),
                      ),
                  ],
                ),
              ),
            ),
          if (v.partClock case final c?)
            Padding(
              padding: const EdgeInsets.only(top: 10),
              child: Beat(
                (context, now) => Text(
                  c.kind == 'part'
                      ? l.timeLeft(mmss(clockSeconds(c, now)))
                      : l.nextRoundIn(mmss(clockSeconds(c, now))),
                  style: context.even(
                    context.text.titleSmall!.copyWith(
                      color: context.colors.primary,
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _Piece extends StatelessWidget {
  const _Piece({required this.share, required this.here});
  final double share;
  final bool here;

  @override
  Widget build(BuildContext context) => Container(
    height: 6,
    decoration: BoxDecoration(
      color: context.frisk.line,
      borderRadius: BorderRadius.circular(3),
      border: here
          ? Border.all(color: context.colors.primary, width: 1.5)
          : null,
    ),
    child: FractionallySizedBox(
      alignment: Alignment.centerLeft,
      widthFactor: share.clamp(0, 1),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: context.colors.primary,
          borderRadius: BorderRadius.circular(3),
        ),
      ),
    ),
  );
}

/// The one large button of each moment.
class _Big extends StatelessWidget {
  /// Always the same one, also when what is round it comes and goes: a tap that began while
  /// the keyboard was up still counts.
  const _Big(this.label, this.icon, this.onTap)
    : super(key: const ValueKey('big'));
  final String label;
  final IconData icon;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => FilledButton.icon(
    key: const ValueKey('train'),
    style: FilledButton.styleFrom(
      minimumSize: const Size(0, 66),
      iconSize: 24,
      textStyle: context.text.titleLarge!.copyWith(fontSize: 20),
    ),
    onPressed: onTap,
    icon: Icon(icon),
    label: Text(label),
  );
}

/// What is always under it: the whole workout, and a pause while a clock runs.
class _Under extends StatelessWidget {
  const _Under(this.v);
  final TrainingView v;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final runs = v.clock != null || v.partClock != null;
    return Container(
      // the same whether there is anything in it, so that nothing moves
      constraints: const BoxConstraints(minHeight: 48),
      padding: const EdgeInsets.only(top: 8),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 8,
        children: [
          if (runs && v.paused == null)
            TextButton.icon(
              onPressed: () =>
                  Trainer.instance.act(context, (t) => core.trainPause(now: t)),
              icon: const Icon(Ic.pause),
              label: Text(l.pause),
            ),
          if (!v.timer)
            TextButton.icon(
              onPressed: () => openWhole(context),
              icon: const Icon(Ic.list),
              label: Text(l.wholeWorkout),
            ),
        ],
      ),
    );
  }
}

/// How many reps, or how far, a set is: to change with a thumb, or to write.
class _Much extends StatelessWidget {
  const _Much(this.s, this.onChanged);
  final TrainSet s;
  final ValueChanged<SetValues> onChanged;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    if (s.count != 'distance') {
      return BigStep(
        value: numText(s.reps ?? 0),
        unit: s.sides ? l.repsPerSide : l.reps,
        onWrite: (v) => onChanged(valuesOf(s, reps: v ?? 0)),
        onStep: (d) =>
            onChanged(valuesOf(s, reps: math.max(0, (s.reps ?? 0) + d))),
      );
    }
    final m = s.meters ?? 0;
    // short ones are said in metres
    final short = m > 0 && m < 1000;
    return BigStep(
      value: short ? numText(m) : numText(m / 1000),
      unit: short ? 'm' : 'km',
      onWrite: (v) =>
          onChanged(valuesOf(s, meters: (v ?? 0) * (short ? 1 : 1000))),
      onStep: (d) {
        final by = (d > 0 ? m < 200 : m <= 200) && short ? 10 : 100;
        onChanged(valuesOf(s, meters: math.max(0, m + d * by)));
      },
    );
  }
}

/// What to do now: the exercise, its sets, how many and how heavy.
class _Do extends StatefulWidget {
  const _Do(this.v, this.n, this.typing);
  final TrainingView v;
  final TrainNow n;
  final bool typing;

  @override
  State<_Do> createState() => _DoState();
}

class _DoState extends State<_Do> {
  /// The set that is to have a weight, before it says which.
  int? _weighing;

  /// The weight taken away last: what one gets back.
  double? _was;

  @override
  Widget build(BuildContext context) {
    final TrainingView v = widget.v;
    final TrainNow n = widget.n;
    final l = context.l10n;
    final it = Trainer.instance;
    final row = v.row(n.group);
    final s = v.set(n.index);
    final kg = s.weight ?? 0;
    // a weight is there, or it isn't: taken down to nothing it goes away
    void weigh(double to) {
      setState(() {
        _weighing = to > 0 ? s.index : null;
        if (to <= 0 && kg > 0) _was = kg;
      });
      it.act(
        context,
        (t) => core.trainSet(
          index: s.index,
          values: valuesOf(s, weight: () => to > 0 ? to : null),
          now: t,
        ),
      );
    }

    final typing = widget.typing;
    final clock = n.timed || n.startsPart;
    final small = MediaQuery.sizeOf(context).height < 640;
    void set(SetValues x) => it.act(
      context,
      (t) => core.trainSet(index: s.index, values: x, now: t),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Expanded(
          child: Center(
            child: SingleChildScrollView(
              padding: const EdgeInsets.symmetric(vertical: 10),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (n.photo != null && !small && !typing)
                    Padding(
                      padding: const EdgeInsets.only(bottom: 14),
                      child: Center(
                        child: ClipRRect(
                          borderRadius: radius,
                          child: SizedBox(
                            width: 220,
                            height: 150,
                            child: Photo(n.photo, pixels: 660),
                          ),
                        ),
                      ),
                    ),
                  if (n.section.isNotEmpty || n.partText.isNotEmpty)
                    Text(
                      [
                        n.section,
                        n.partText,
                      ].where((x) => x.isNotEmpty).join(' · '),
                      style: context.small.copyWith(fontSize: 14),
                    ),
                  _Name(n, row),
                  if (n.note.isNotEmpty)
                    Padding(
                      padding: const EdgeInsets.only(top: 2),
                      child: Text(n.note, style: context.text.bodyLarge),
                    ),
                  Padding(
                    padding: const EdgeInsets.only(top: 4),
                    child: Text(
                      [
                        if (n.aim.isNotEmpty)
                          n.exercise == null ? n.aim : l.aimFor(n.aim),
                        if (n.last.isNotEmpty) l.lastTime(n.last),
                      ].join(' · '),
                      style: context.muted,
                    ),
                  ),
                  const SizedBox(height: 14),
                  if (n.exercise != null) _Sets(row, n),
                  if (n.exercise != null && !n.startsPart) ...[
                    const SizedBox(height: 12),
                    if (!n.timed)
                      _Much(s, set)
                    else if (s.sides)
                      Text(l.perSide, style: context.muted),
                    if (kg != 0 || _weighing == s.index)
                      Padding(
                        padding: const EdgeInsets.only(top: 8),
                        child: BigStep(
                          key: const ValueKey('weight'),
                          value: numText(kg),
                          unit: 'kg',
                          onWrite: (to) => weigh(to ?? 0),
                          onStep: (d) => weigh(stepWeight(kg, d)),
                          onClear: () => weigh(0),
                        ),
                      )
                    else
                      Align(
                        alignment: Alignment.centerLeft,
                        child: TextButton.icon(
                          style: TextButton.styleFrom(padding: EdgeInsets.zero),
                          // as heavy as last time, or from nothing
                          onPressed: () {
                            final last = _was ?? row.weight;
                            last != null && last > 0
                                ? weigh(last)
                                : setState(() => _weighing = s.index);
                          },
                          icon: const Icon(Ic.plus),
                          label: Text(l.addWeight),
                        ),
                      ),
                  ],
                ],
              ),
            ),
          ),
        ),
        if (v.lastAt != null && !clock && !typing)
          Beat(
            (context, now) => Padding(
              padding: const EdgeInsets.only(bottom: 8),
              child: Text(
                l.sinceLast(mmss((now - v.lastAt!) / 1000)),
                textAlign: TextAlign.center,
                style: context.even(context.small),
              ),
            ),
          ),
        if (clock)
          _Big(
            l.startClock,
            Ic.play,
            () => it.act(context, (t) => core.trainClock(now: t)),
          )
        else
          _Big(
            l.doneSet,
            Ic.checkBold,
            () => it.act(context, (t) => core.trainDone(now: t)),
          ),
        if (n.timed && !n.startsPart || s.count == 'distance')
          TextButton(
            onPressed: () => it.act(
              context,
              (t) => s.count == 'distance'
                  ? core.trainClock(now: t)
                  : core.trainDone(now: t),
            ),
            child: Text(s.count == 'distance' ? l.startClock : l.tickOff),
          ),
        if (!typing) _Under(v),
      ],
    );
  }
}

/// The name of the exercise, large; how it is done; and what else can be done with it.
class _Name extends StatelessWidget {
  const _Name(this.n, this.row);
  final TrainNow n;
  final TrainRow row;

  @override
  Widget build(BuildContext context) => Row(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      Expanded(
        child: Semantics(
          header: true,
          child: Text(n.title, style: context.text.headlineLarge),
        ),
      ),
      if (n.exercise case final id?) HowInfo(id),
      Builder(
        builder: (button) => IconButton(
          icon: const Icon(Ic.more),
          tooltip: context.l10n.moreToDo,
          onPressed: () => openCmds(
            button,
            rowCmds(
              context,
              row,
              set: n.exercise == null
                  ? null
                  : row.sets.where((s) => s.index == n.index).firstOrNull,
            ),
          ),
        ),
      ),
    ],
  );
}

/// What can be done with an exercise on the way.
List<Cmd> rowCmds(BuildContext context, TrainRow r, {TrainSet? set}) {
  final l = context.l10n;
  final it = Trainer.instance;
  return [
    if (r.exercise != null && r.sets.any((s) => !s.done))
      Cmd(Ic.edit, l.changeHow, () async {
        final is_ = await core.trainRow(group: r.group);
        if (is_ == null || !context.mounted) return;
        final to = await openRow(
          context,
          row: is_,
          use: RowUse.change,
          mode: r.bySets ? 'sets' : 'rounds',
        );
        if (to == null || !context.mounted) return;
        await it.act(
          context,
          (t) => core.trainAs(group: r.group, row: to, now: t),
        );
      }),
    if (r.exercise case final id?)
      Cmd(Ic.swap, l.swapExercise, () async {
        final to = await pickExercise(context, title: l.swapFor, near: id);
        if (to == null || !context.mounted) return;
        await it.act(
          context,
          (t) => core.trainExercise(group: r.group, exercise: to, now: t),
        );
      }),
    if (r.bySets) ...[
      Cmd(
        Ic.plus,
        l.oneMoreSet,
        () => it.act(
          context,
          (t) => core.trainSets(group: r.group, more: true, now: t),
        ),
      ),
      if (r.sets.length > 1 && r.sets.any((s) => !s.done))
        Cmd(
          Ic.minus,
          l.oneSetLess,
          () => it.act(
            context,
            (t) => core.trainSets(group: r.group, more: false, now: t),
          ),
        ),
    ],
    if (set != null)
      Cmd(
        Ic.flame,
        l.warmUpSet,
        () => it.act(
          context,
          (t) => core.trainSet(
            index: set.index,
            values: valuesOf(set, warm: !set.warm),
            now: t,
          ),
        ),
        on: set.warm,
      ),
    Cmd(
      Ic.skip,
      r.exercise == null ? l.skipThis : l.skipExercise,
      () => it.act(context, (t) => core.trainSkip(group: r.group, now: t)),
    ),
  ];
}

/// The sets of the row: those done say how it went and can be corrected.
class _Sets extends StatelessWidget {
  const _Sets(this.row, this.n);
  final TrainRow row;
  final TrainNow n;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Wrap(
      spacing: 6,
      runSpacing: 6,
      children: [
        for (final s in row.sets)
          if (!s.skipped)
            Semantics(
              button: s.done,
              selected: s.index == n.index,
              child: InkWell(
                customBorder: const StadiumBorder(),
                onTap: s.index == n.index
                    ? null
                    : s.done
                    ? () => openSet(context, s, row.title)
                    : () => Trainer.instance.act(
                        context,
                        (t) => core.trainJump(index: s.index, now: t),
                      ),
                child: Container(
                  constraints: const BoxConstraints(minHeight: 34),
                  padding: const EdgeInsets.symmetric(
                    horizontal: 13,
                    vertical: 7,
                  ),
                  decoration: ShapeDecoration(
                    color: s.done ? context.colors.primaryContainer : null,
                    shape: StadiumBorder(
                      side: BorderSide(
                        width: 1.5,
                        color: s.done
                            ? context.colors.primaryContainer
                            : s.index == n.index
                            ? context.colors.primary
                            : context.frisk.line,
                      ),
                    ),
                  ),
                  child: Text(
                    s.done
                        ? s.text
                        : s.warm
                        ? l.warmUpShort
                        : n.round
                        ? l.roundN('${s.nr}')
                        : l.setN('${s.nr}'),
                    style: context.even(
                      context.text.labelMedium!.copyWith(
                        color: s.done
                            ? context.colors.primary
                            : s.index == n.index
                            ? null
                            : context.frisk.muted,
                      ),
                    ),
                  ),
                ),
              ),
            ),
      ],
    );
  }
}

/// − a number +, for tired hands. A tap on the number writes it instead, there; a cross takes
/// it away.
class BigStep extends StatefulWidget {
  const BigStep({
    super.key,
    required this.value,
    required this.unit,
    required this.onStep,
    this.onWrite,
    this.onClear,
  });
  final String value, unit;
  final ValueChanged<int> onStep;

  /// None: nothing was written. Without it the number is only stepped.
  final ValueChanged<double?>? onWrite;
  final VoidCallback? onClear;

  @override
  State<BigStep> createState() => _BigStepState();
}

class _BigStepState extends State<BigStep> {
  final _text = TextEditingController();
  final _focus = FocusNode();
  bool _writing = false;

  @override
  void initState() {
    super.initState();
    _focus.addListener(() {
      if (!_focus.hasFocus) _done();
    });
  }

  @override
  void dispose() {
    _text.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _write() {
    _text.text = widget.value;
    _text.selection = TextSelection(
      baseOffset: 0,
      extentOffset: _text.text.length,
    );
    setState(() => _writing = true);
    _focus.requestFocus();
  }

  void _done() {
    if (!_writing) return;
    setState(() => _writing = false);
    final to = _text.text.trim();
    if (to == widget.value) return;
    final n = readNumber(text: to);
    // what isn't a number changes nothing
    if (n != null || to.isEmpty) widget.onWrite!(n);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final big = context.even(
      context.text.headlineLarge!.copyWith(fontSize: 38),
    );
    final number = _writing
        ? SizedBox(
            height: 58,
            child: Center(
              child: TextField(
                key: const ValueKey('amount'),
                controller: _text,
                focusNode: _focus,
                textAlign: TextAlign.center,
                keyboardType: const TextInputType.numberWithOptions(
                  decimal: true,
                ),
                style: big,
                // the box round all of it is lit instead
                decoration: const InputDecoration(
                  hintText: '–',
                  filled: false,
                  isDense: true,
                  contentPadding: EdgeInsets.zero,
                  border: InputBorder.none,
                  enabledBorder: InputBorder.none,
                  focusedBorder: InputBorder.none,
                ),
                onTapOutside: (_) => _focus.unfocus(),
                onSubmitted: (_) => _done(),
              ),
            ),
          )
        : InkWell(
            borderRadius: radius,
            onTap: widget.onWrite == null ? null : _write,
            child: ConstrainedBox(
              constraints: const BoxConstraints(minHeight: 58),
              child: Center(
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  child: Text.rich(
                    TextSpan(
                      text: widget.value,
                      style: big,
                      children: [
                        TextSpan(text: ' ${widget.unit}', style: context.muted),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          );
    return Container(
      padding: const EdgeInsets.all(8),
      decoration: BoxDecoration(
        color: context.frisk.soft,
        borderRadius: BorderRadius.circular(14),
        border: Border.all(
          width: 1.5,
          color: _writing ? context.colors.primary : Colors.transparent,
        ),
      ),
      child: Row(
        children: [
          RoundStep(
            icon: Ic.minusBold,
            label: '${l.less}: ${widget.unit}',
            size: 58,
            onTap: () => widget.onStep(-1),
          ),
          // as wide as the cross on the other side, where there is room
          if (widget.onClear != null && MediaQuery.sizeOf(context).width >= 360)
            const SizedBox(width: 36),
          Expanded(
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 4),
              child: number,
            ),
          ),
          if (widget.onClear case final clear?)
            SizedBox(
              width: 36,
              height: 58,
              child: IconButton(
                padding: EdgeInsets.zero,
                icon: const Icon(Ic.close, size: 16),
                color: context.frisk.muted,
                tooltip: l.noWeight,
                onPressed: clear,
              ),
            ),
          RoundStep(
            icon: Ic.plusBold,
            label: '${l.more}: ${widget.unit}',
            size: 58,
            onTap: () => widget.onStep(1),
          ),
        ],
      ),
    );
  }
}

/// A round clock with its time in the middle, and a mark where it is enough.
class _Ring extends StatelessWidget {
  const _Ring(this.c, {this.over = '', this.under = ''});
  final ClockView c;
  final String over, under;

  @override
  Widget build(BuildContext context) {
    final tall = MediaQuery.sizeOf(context).height;
    return Beat((context, now) {
      final until = c.until;
      final whole = until == null ? 0 : until - c.from;
      final gone = whole == 0 ? 0.0 : ((now - c.from) / whole).clamp(0.0, 1.0);
      final mark = c.mark;
      final up = c.kind == 'up';
      return Center(
        child: SizedBox.square(
          dimension: (tall * 0.33).clamp(150, 260),
          child: CustomPaint(
            painter: _RingPainter(
              share: up ? gone : 1 - gone,
              mark: mark == null || whole == 0 ? null : (mark - c.from) / whole,
              track: context.frisk.line,
              fill: c.kind == 'ready'
                  ? context.frisk.muted
                  : context.colors.primary,
              dot: context.frisk.copper,
            ),
            child: Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  if (over.isNotEmpty) Text(over, style: context.muted),
                  Text(
                    mmss(clockSeconds(c, now)),
                    style: context.even(
                      context.text.headlineLarge!.copyWith(
                        fontSize: 56,
                        height: 1.05,
                        color: mark != null && now >= mark
                            ? context.colors.primary
                            : null,
                      ),
                    ),
                  ),
                  if (under.isNotEmpty) Text(under, style: context.small),
                ],
              ),
            ),
          ),
        ),
      );
    });
  }
}

class _RingPainter extends CustomPainter {
  const _RingPainter({
    required this.share,
    required this.mark,
    required this.track,
    required this.fill,
    required this.dot,
  });
  final double share;
  final double? mark;
  final Color track, fill, dot;

  @override
  void paint(Canvas canvas, Size size) {
    const w = 12.0;
    final arc = (Offset.zero & size).deflate(w / 2);
    final p = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = w
      ..strokeCap = StrokeCap.round;
    canvas.drawArc(arc, 0, math.pi * 2, false, p..color = track);
    if (share > 0) {
      canvas.drawArc(
        arc,
        -math.pi / 2,
        math.pi * 2 * share,
        false,
        p..color = fill,
      );
    }
    if (mark case final m?) {
      final a = -math.pi / 2 + math.pi * 2 * m;
      canvas.drawCircle(
        arc.center + Offset(math.cos(a), math.sin(a)) * (arc.width / 2),
        w * 0.75,
        Paint()..color = dot,
      );
    }
  }

  @override
  bool shouldRepaint(_RingPainter old) =>
      old.share != share || old.fill != fill || old.track != track;
}

/// Resting: how long is left, what is next, and what one just did, to correct.
class _Rest extends StatelessWidget {
  const _Rest(this.v, this.n, this.typing);
  final TrainingView v;
  final TrainNow n;
  final bool typing;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final it = Trainer.instance;
    final last = v.last == null ? null : v.set(v.last!);
    final lastRow = last == null
        ? null
        : v.rows.firstWhere((r) => r.sets.contains(last));
    final next = v.set(n.index);
    Widget pill(String label, VoidCallback onTap) => OutlinedButton(
      style: OutlinedButton.styleFrom(
        minimumSize: const Size(0, 50),
        padding: const EdgeInsets.symmetric(horizontal: 18),
      ),
      onPressed: onTap,
      child: Text(label),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Expanded(
          child: Center(
            child: SingleChildScrollView(
              padding: const EdgeInsets.symmetric(vertical: 10),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: 16,
                children: [
                  _Ring(v.clock!, over: l.rest),
                  Row(
                    mainAxisAlignment: MainAxisAlignment.center,
                    spacing: 9,
                    children: [
                      pill(
                        '−15 s',
                        () => it.act(
                          context,
                          (t) => core.trainAddRest(seconds: -15, now: t),
                        ),
                      ),
                      pill(
                        l.skipRest,
                        () =>
                            it.act(context, (t) => core.trainSkipRest(now: t)),
                      ),
                      pill(
                        '+15 s',
                        () => it.act(
                          context,
                          (t) => core.trainAddRest(seconds: 15, now: t),
                        ),
                      ),
                    ],
                  ),
                  Container(
                    padding: const EdgeInsets.symmetric(
                      horizontal: 14,
                      vertical: 11,
                    ),
                    decoration: BoxDecoration(
                      color: context.colors.primaryContainer,
                      borderRadius: radius,
                    ),
                    child: Row(
                      spacing: 11,
                      children: [
                        Icon(Ic.arrowRight, color: context.colors.primary),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                setTitle(l, n),
                                style: context.text.titleSmall!.copyWith(
                                  fontSize: 16,
                                ),
                              ),
                              if ([
                                    n.aim,
                                    if (next.weight case final w? when w != 0)
                                      '${numText(w)} kg',
                                    n.note,
                                  ].where((x) => x.isNotEmpty).join(' · ')
                                  case final s when s.isNotEmpty)
                                Text(s, style: context.small),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                  if (last != null && lastRow?.exercise != null)
                    Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      spacing: 6,
                      children: [
                        Row(
                          children: [
                            Expanded(
                              child: Text(
                                l.lastSet(lastRow!.title),
                                style: context.small,
                              ),
                            ),
                            IconButton(
                              icon: const Icon(Ic.edit, size: 18),
                              tooltip: l.changeSet,
                              onPressed: () =>
                                  openSet(context, last, lastRow.title),
                            ),
                          ],
                        ),
                        if (last.count == 'reps')
                          _Much(
                            last,
                            (x) => it.act(
                              context,
                              (t) => core.trainSet(
                                index: last.index,
                                values: x,
                                now: t,
                              ),
                            ),
                          )
                        else
                          Text(last.text, style: context.text.titleMedium),
                      ],
                    ),
                ],
              ),
            ),
          ),
        ),
        if (v.paused != null)
          _Big(
            l.goOn,
            Ic.play,
            () => it.act(context, (t) => core.trainPause(now: t)),
          ),
        if (!typing) _Under(v),
      ],
    );
  }
}

/// "Bänkpress, set 2 av 3".
String setTitle(L10n l, TrainNow n) => [
  n.title,
  if (n.of != 1)
    n.round
        ? n.of == 0
              ? l.roundN('${n.nr}').toLowerCase()
              : l.roundOf('${n.nr}', '${n.of}')
        : l.setOf('${n.nr}', '${n.of}'),
].join(', ');

/// A clock runs: getting into place, holding, or for a time.
class _Clock extends StatelessWidget {
  const _Clock(this.v, this.n);
  final TrainingView v;
  final TrainNow n;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final it = Trainer.instance;
    final c = v.clock!;
    final ready = c.kind == 'ready';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Expanded(
          child: Center(
            child: SingleChildScrollView(
              child: Column(
                spacing: 18,
                children: [
                  if (!v.timer)
                    Text(
                      setTitle(l, n),
                      textAlign: TextAlign.center,
                      style: context.text.headlineMedium!.copyWith(
                        fontSize: 26,
                      ),
                    ),
                  if (v.timer && n.of != 1)
                    Text(
                      n.of == 0
                          ? l.roundN('${n.nr}')
                          : l.roundNOf('${n.nr}', '${n.of}'),
                      style: context.text.headlineMedium!.copyWith(
                        fontSize: 26,
                      ),
                    ),
                  _Ring(
                    c,
                    over: ready
                        ? n.otherSide
                              ? l.changeSide
                              : l.getReady
                        : n.otherSide
                        ? l.otherSide
                        : '',
                    under: ready
                        ? ''
                        : c.kind == 'up'
                        ? n.aim.isEmpty || n.aim == 'max'
                              ? ''
                              : l.aimFor(n.aim)
                        : l.remainingTime,
                  ),
                  if (n.note.isNotEmpty)
                    Text(n.note, style: context.text.bodyLarge),
                ],
              ),
            ),
          ),
        ),
        if (v.paused != null)
          _Big(
            l.goOn,
            Ic.play,
            () => it.act(context, (t) => core.trainPause(now: t)),
          )
        else if (ready)
          _Big(
            l.startNow,
            Ic.play,
            () => it.act(context, (t) => core.trainClock(now: t)),
          )
        else
          _Big(
            l.doneSet,
            Ic.checkBold,
            () => it.act(context, (t) => core.trainDone(now: t)),
          ),
        _Under(v),
      ],
    );
  }
}

/// Without a workout: nothing in it yet.
class _Nothing extends StatelessWidget {
  const _Nothing();

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Expanded(
        child: Center(
          child: SingleChildScrollView(
            child: Empty(
              icon: Ic.dumbbell,
              title: context.l10n.emptyTraining,
              help: context.l10n.emptyTrainingHelp,
            ),
          ),
        ),
      ),
      _Big(context.l10n.addExercise, Ic.plusBold, () => addToTraining(context)),
      const SizedBox(height: 12),
    ],
  );
}

/// One more exercise, last, done as one says.
Future<void> addToTraining(BuildContext context) async {
  final row = await openRow(context, use: RowUse.add);
  if (row == null || !context.mounted) return;
  await Trainer.instance.act(context, (t) => core.trainAs(row: row, now: t));
}

/// A clock of its own has come to its end.
class _TimeIsUp extends StatelessWidget {
  const _TimeIsUp(this.v);
  final TrainingView v;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Expanded(
        child: Center(
          child: SingleChildScrollView(
            child: Empty(icon: Ic.clock, title: context.l10n.timeIsUp),
          ),
        ),
      ),
      _Big(context.l10n.close, Ic.checkBold, () async {
        final navigator = Navigator.of(context);
        await core.throwTraining();
        navigator.pop();
        await Trainer.instance.gone();
      }),
      const SizedBox(height: 12),
    ],
  );
}

/// All of it: what is done, what is left, and where to go. A tap goes there.
Future<void> openWhole(BuildContext context) => showAppSheet<void>(
  context,
  (context) => ListenableBuilder(
    listenable: Trainer.instance,
    builder: (context, _) {
      final l = context.l10n;
      final v = Trainer.instance.now;
      if (v == null) return const SizedBox.shrink();
      String? part;
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final r in v.rows) ...[
            if (r.section != part && (part = r.section).isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 14, bottom: 2),
                child: Kicker(r.section),
              ),
            _WholeRow(r, here: r.group == v.now?.group),
          ],
          const SizedBox(height: 6),
          Hit(
            accent: true,
            last: true,
            icon: Ic.plus,
            title: l.addExercise,
            onTap: () => addToTraining(context),
          ),
        ],
      );
    },
  ),
  title: context.l10n.wholeWorkout,
);

class _WholeRow extends StatelessWidget {
  const _WholeRow(this.r, {required this.here});
  final TrainRow r;
  final bool here;

  @override
  Widget build(BuildContext context) {
    final done = r.sets.where((s) => s.done).length;
    final over = r.sets.every((s) => s.done || s.skipped);
    final next = r.sets.where((s) => !s.done && !s.skipped).firstOrNull;
    return Container(
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: context.frisk.line)),
      ),
      child: Row(
        children: [
          Expanded(
            child: InkWell(
              onTap: () async {
                final to = next ?? r.sets.first;
                final ok = await Trainer.instance.act(
                  context,
                  (t) => core.trainJump(index: to.index, now: t),
                );
                if (ok && context.mounted) Navigator.pop(context);
              },
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 11),
                child: Row(
                  spacing: 10,
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            r.title,
                            style: context.text.bodyMedium!.copyWith(
                              fontWeight: here
                                  ? FontWeight.w700
                                  : FontWeight.w400,
                              color: here ? context.colors.primary : null,
                            ),
                          ),
                          if (r.exercise != null)
                            Text(
                              [
                                for (final s in r.sets)
                                  s.done
                                      ? s.text
                                      : s.skipped
                                      ? '×'
                                      : '–',
                              ].join(' · '),
                              style: context.even(context.small),
                            ),
                        ],
                      ),
                    ),
                    over
                        ? Icon(
                            done > 0 ? Ic.checkBold : Ic.skip,
                            size: 18,
                            color: done > 0
                                ? context.colors.primary
                                : context.frisk.muted,
                          )
                        : Text(
                            '$done/${r.sets.length}',
                            style: context.even(context.small),
                          ),
                  ],
                ),
              ),
            ),
          ),
          if (r.exercise != null)
            Builder(
              builder: (button) => IconButton(
                icon: const Icon(Ic.more),
                tooltip: '${context.l10n.moreToDo}: ${r.title}',
                onPressed: () => openCmds(button, rowCmds(context, r)),
              ),
            )
          else
            const SizedBox(width: 44, height: 44),
        ],
      ),
    );
  }
}

/// How it went, and into the log with it.
class _Finish extends StatefulWidget {
  const _Finish(this.v, {this.onBack});
  final TrainingView v;

  /// There was something left to do.
  final VoidCallback? onBack;

  @override
  State<_Finish> createState() => _FinishState();
}

class _FinishState extends State<_Finish> {
  final _note = TextEditingController();
  late final _title = TextEditingController(text: widget.v.title);
  String _effort = 'ok';
  bool _keep = false, _busy = false;

  @override
  void dispose() {
    _note.dispose();
    _title.dispose();
    super.dispose();
  }

  Future<void> _save() async {
    setState(() => _busy = true);
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    final navigator = Navigator.of(context);
    final day = widget.v.day;
    try {
      await core.finishTraining(
        title: _title.text,
        effort: _effort,
        note: _note.text,
        keep: _keep,
        now: Trainer.time,
      );
    } catch (e) {
      setState(() => _busy = false);
      return say(messenger, problem(l, e));
    }
    navigator.pop();
    await Trainer.instance.gone();
    logDay.value = day;
    await Frame.instance.go(Part.log, tab: 0);
    Changes.instance.bump();
    say(messenger, l.trainingLogged);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Expanded(
          child: Loader<TrainingSummary?>(
            watch: widget.v,
            load: () => core.trainingSummary(now: Trainer.time),
            builder: (context, s) => s == null
                ? const SizedBox.shrink()
                : ListView(
                    padding: const EdgeInsets.fromLTRB(20, 12, 20, 24),
                    children: [
                      PageTitle(l.trainingDone),
                      const SizedBox(height: 14),
                      Row(
                        spacing: 8,
                        children: [
                          for (final (value, name) in [
                            (mmss(s.seconds), l.timeWord.toLowerCase()),
                            ('${s.sets}', l.sets),
                            if (s.kg != null) (n0(s.kg!), l.kgLifted),
                          ])
                            Expanded(child: Figure(value, name)),
                        ],
                      ),
                      if (s.bests.isNotEmpty) ...[
                        const SizedBox(height: 14),
                        Notice(
                          '${l.newBest(s.bests.length)}\n${s.bests.join('\n')}',
                        ),
                      ],
                      const SizedBox(height: 20),
                      Field(
                        l.howWasIt,
                        child: EffortPick(
                          _effort,
                          (e) => setState(() => _effort = e),
                        ),
                      ),
                      const SizedBox(height: 18),
                      TextBox(
                        controller: _note,
                        label: l.trainingNote,
                        hint: l.trainingNoteHint,
                        minLines: 2,
                        maxLines: 5,
                      ),
                      const SizedBox(height: 12),
                      if (!s.workout)
                        CheckRow(
                          l.saveAsWorkout,
                          on: _keep,
                          onChanged: (on) => setState(() => _keep = on),
                        )
                      else if (s.changed)
                        CheckRow(
                          l.changeWorkoutToo,
                          on: _keep,
                          onChanged: (on) => setState(() => _keep = on),
                        ),
                      if (!s.workout && _keep) ...[
                        const SizedBox(height: 10),
                        TextBox(controller: _title, label: l.workoutName),
                      ],
                      const SizedBox(height: 10),
                      if (widget.onBack != null)
                        Align(
                          alignment: Alignment.centerLeft,
                          child: TextButton(
                            style: TextButton.styleFrom(
                              padding: EdgeInsets.zero,
                            ),
                            onPressed: widget.onBack,
                            child: Text(l.goOnTraining),
                          ),
                        )
                      else
                        Align(
                          alignment: Alignment.centerLeft,
                          child: TextButton.icon(
                            style: TextButton.styleFrom(
                              padding: EdgeInsets.zero,
                            ),
                            onPressed: () => addToTraining(context),
                            icon: const Icon(Ic.plus),
                            label: Text(l.addExercise),
                          ),
                        ),
                    ],
                  ),
          ),
        ),
        Padding(
          padding: const EdgeInsets.fromLTRB(20, 8, 20, 14),
          child: _Big(l.saveInLog, Ic.checkBold, () => _busy ? null : _save()),
        ),
      ],
    );
  }
}

/// The workout going on, under the pages while something else shows.
class TrainBar extends StatelessWidget {
  const TrainBar({super.key});

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Trainer.instance,
    builder: (context, _) {
      final it = Trainer.instance;
      final v = it.now;
      if (v == null ||
          it.shown ||
          MediaQuery.viewInsetsOf(context).bottom > 0) {
        return const SizedBox.shrink();
      }
      final l = context.l10n;
      final c = v.clock;
      final n = v.now;
      final what = c?.kind == 'rest'
          ? l.rest
          : n == null
          ? l.trainingDone
          : setTitle(l, n);
      return Material(
        color: context.colors.primaryContainer,
        child: InkWell(
          key: const ValueKey('training'),
          onTap: () => openTraining(context),
          child: SafeArea(
            top: false,
            child: Padding(
              padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 9),
              child: Row(
                spacing: 13,
                children: [
                  Icon(Ic.dumbbell, color: context.colors.primary),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          v.title,
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: context.text.titleSmall,
                        ),
                        if (!v.timer)
                          Text(
                            what,
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            style: context.small,
                          ),
                      ],
                    ),
                  ),
                  Beat(
                    (context, now) => Text(
                      c != null
                          ? mmss(clockSeconds(c, now))
                          : mmss((now - v.started) / 1000),
                      style: context.even(
                        context.text.titleMedium!.copyWith(
                          fontSize: 20,
                          color: context.colors.primary,
                        ),
                      ),
                    ),
                  ),
                  Icon(Ic.chevronUp, size: 20, color: context.colors.primary),
                ],
              ),
            ),
          ),
        ),
      );
    },
  );
}
