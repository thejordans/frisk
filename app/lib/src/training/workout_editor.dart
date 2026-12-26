import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../photos/photos_field.dart';
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/form_page.dart';
import '../ui/movable.dart';
import '../ui/widgets.dart';
import 'exercise_editor.dart';
import 'pick_exercise.dart';
import 'row_sheet.dart';

/// Changes a workout (null: a new one). Returns its id when saved.
Future<String?> openWorkoutEditor(BuildContext context, String? id) async {
  final WorkoutDraft d;
  final ExerciseChoices c;
  try {
    d = await core.workoutDraft(id: id);
    c = await core.exerciseChoices();
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  return openForm<String>(context, (_) => _WorkoutEditor(d, c));
}

/// A row, and which one it is while others move.
class _Edit {
  _Edit(this.row);
  RowDraft row;
}

class _Block {
  _Block(this.part, this.rows);
  _Block.of(BlockDraft p) : this(p, [for (final r in p.rows) _Edit(r)]);

  /// How it is done; its rows are in `rows`.
  BlockDraft part;
  final List<_Edit> rows;

  BlockDraft get whole => BlockDraft(
    id: part.id,
    name: part.name,
    mode: part.mode,
    rounds: part.rounds,
    seconds: part.seconds,
    rest: part.rest,
    flow: part.flow,
    rows: [for (final r in rows) r.row],
  );
}

class _WorkoutEditor extends StatefulWidget {
  const _WorkoutEditor(this.d, this.choices);
  final WorkoutDraft d;
  final ExerciseChoices choices;

  @override
  State<_WorkoutEditor> createState() => _WorkoutEditorState();
}

class _WorkoutEditorState extends State<_WorkoutEditor> {
  WorkoutDraft get _d => widget.d;
  late final _name = TextEditingController(text: _d.name);
  late final _note = TextEditingController(text: _d.note);
  late final _groups = [..._d.groups];
  late List<DraftPhoto> _photos = _d.photos;
  late final _blocks = [for (final p in _d.parts) _Block.of(p)];
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    if (_blocks.isEmpty) _blocks.add(_Block.of(core.newPart()));
  }

  @override
  void dispose() {
    _name.dispose();
    _note.dispose();
    super.dispose();
  }

  String _state() => [
    _name.text,
    _note.text,
    _groups.join('|'),
    for (final p in _photos) '${p.id} ${p.blob} ${p.quarterTurns} ${p.crop?.x}',
    for (final b in _blocks) ...[
      '${b.part.name} ${core.partWords(block: b.part)} ${b.part.rest} ${b.part.flow}',
      for (final r in b.rows)
        '${r.row.title} ${r.row.detail} ${r.row.note} ${r.row.variant} ${r.row.rest}',
    ],
  ].join('\u0000');

  _Block _blockOf(_Edit r) => _blocks.firstWhere((b) => b.rows.contains(r));

  /// What the next row begins with: as many sets as the one before it.
  int _sets(_Block b) =>
      b.rows.reversed
          .where((r) => r.row.exercise != null)
          .firstOrNull
          ?.row
          .sets ??
      _blocks.reversed
          .expand((b) => b.rows.reversed)
          .where((r) => r.row.exercise != null)
          .firstOrNull
          ?.row
          .sets ??
      3;

  Future<void> _addExercise(_Block b) async {
    final id = await pickExercise(context, title: context.l10n.addExercise);
    if (id == null || !mounted) return;
    RowDraft? row;
    await change(
      context,
      () async => row = await core.newRow(
        exercise: id,
        sets: _sets(b),
        mode: b.part.mode,
      ),
    );
    if (row == null || !mounted) return;
    setState(() => b.rows.add(_Edit(row!)));
  }

  Future<void> _addWords(_Block b) async {
    final row = await openWords(context, null);
    if (row != null && mounted) setState(() => b.rows.add(_Edit(row)));
  }

  Future<void> _editRow(_Edit r) async {
    final b = _blockOf(r);
    void remove() => _remove(r);
    final got = r.row.exercise == null
        ? await openWords(context, r.row, onRemove: remove)
        : await openRow(
            context,
            r.row,
            mode: b.part.mode,
            ranges: widget.choices.ranges,
            onRemove: remove,
          );
    if (got != null && mounted) setState(() => r.row = got);
  }

  void _remove(_Edit r) {
    final b = _blockOf(r);
    final at = b.rows.indexOf(r);
    final l = context.l10n;
    setState(() => b.rows.remove(r));
    say(
      ScaffoldMessenger.of(context),
      l.removedDish(r.row.title),
      action: SnackBarAction(
        label: l.undo,
        onPressed: () =>
            setState(() => b.rows.insert(at.clamp(0, b.rows.length), r)),
      ),
    );
  }

  /// Dropped over or under another row; what it says depends on the part it is in.
  Future<void> _drop(_Edit r, _Edit on, {required bool above}) async {
    if (identical(r, on)) return;
    final from = _blockOf(r), to = _blockOf(on);
    setState(() {
      from.rows.remove(r);
      to.rows.insert(to.rows.indexOf(on) + (above ? 0 : 1), r);
    });
    if (from.part.mode != to.part.mode) await _reword(to);
  }

  Future<void> _reword(_Block b) async {
    for (final r in b.rows) {
      r.row = await core.checkRow(row: r.row, mode: b.part.mode);
    }
    if (mounted) setState(() {});
  }

  /// One step up or down, into the next part at the end.
  void _step(_Edit r, int dir) {
    final b = _blockOf(r);
    final at = b.rows.indexOf(r) + dir;
    if (at >= 0 && at < b.rows.length) {
      setState(() {
        b.rows
          ..remove(r)
          ..insert(at, r);
      });
      return;
    }
    final i = _blocks.indexOf(b) + dir;
    if (i < 0 || i >= _blocks.length) return;
    final to = _blocks[i];
    setState(() {
      b.rows.remove(r);
      to.rows.insert(dir < 0 ? to.rows.length : 0, r);
    });
    _reword(to);
  }

  Future<void> _editPart(_Block? b) async {
    final got = await openPart(
      context,
      b?.part ?? core.newPart(),
      isNew: b == null,
      onRemove: b == null || _blocks.length == 1 ? null : () => _removePart(b),
    );
    if (got == null || !mounted) return;
    if (b == null) {
      setState(() => _blocks.add(_Block(got, [])));
    } else {
      setState(() => b.part = got);
      await _reword(b);
    }
  }

  void _removePart(_Block b) {
    final at = _blocks.indexOf(b);
    final l = context.l10n;
    setState(() => _blocks.remove(b));
    say(
      ScaffoldMessenger.of(context),
      l.partRemoved,
      action: SnackBarAction(
        label: l.undo,
        onPressed: () =>
            setState(() => _blocks.insert(at.clamp(0, _blocks.length), b)),
      ),
    );
  }

  void _movePart(_Block b, int dir) => setState(() {
    final at = _blocks.indexOf(b);
    _blocks
      ..removeAt(at)
      ..insert(at + dir, b);
  });

  Future<void> _save() async {
    setState(() => _busy = true);
    String? id;
    await change(context, () async {
      id = await core.saveWorkout(
        draft: WorkoutDraft(
          id: _d.id,
          name: _name.text,
          note: _note.text,
          groups: _groups,
          photos: _photos,
          parts: [for (final b in _blocks) b.whole],
        ),
      );
    });
    if (!mounted) return;
    setState(() => _busy = false);
    if (id != null) Navigator.pop(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final isNew = _d.id == null;
    const gap = SizedBox(height: 18);
    return FormPage(
      part: Part.training,
      training: Training.workouts,
      back: isNew ? l.workoutsTab : _d.name,
      title: isNew ? l.newWorkout : l.editWorkout,
      maxWidth: 720,
      state: _state,
      onSave: _busy ? null : _save,
      children: [
        TextBox(
          controller: _name,
          label: l.fName,
          hint: l.workoutNameHint,
          autofocus: isNew,
        ),
        FormHead(l.inTheWorkout),
        for (final (i, b) in _blocks.indexed) _part(context, i, b),
        Align(
          alignment: Alignment.centerLeft,
          child: OutlinedButton.icon(
            onPressed: () => _editPart(null),
            icon: const Icon(Ic.plus),
            label: Text(l.addPart),
          ),
        ),
        const SizedBox(height: 28),
        Field(
          l.groups,
          hint: l.workoutGroupsHelp,
          child: GroupsField(
            known: widget.choices.groups,
            on: _groups,
            onChanged: () => setState(() {}),
          ),
        ),
        gap,
        TextBox(
          controller: _note,
          label: l.workoutNote,
          minLines: 2,
          maxLines: null,
        ),
        FormHead(l.photosTitle),
        PhotosField(
          photos: _photos,
          onChanged: (p) => setState(() => _photos = p),
        ),
      ],
    );
  }

  Widget _part(BuildContext context, int at, _Block b) {
    final l = context.l10n;
    final how = core.partWords(block: b.part);
    final name = b.part.name.isEmpty ? l.partN('${at + 1}') : b.part.name;
    return DragTarget<_Edit>(
      onWillAcceptWithDetails: (_) => b.rows.isEmpty,
      onAcceptWithDetails: (x) {
        final from = _blockOf(x.data);
        setState(() {
          from.rows.remove(x.data);
          b.rows.add(x.data);
        });
        _reword(b);
      },
      builder: (context, over, _) => Container(
        margin: const EdgeInsets.only(bottom: 14),
        padding: const EdgeInsets.fromLTRB(10, 6, 10, 6),
        decoration: BoxDecoration(
          color: over.isEmpty ? null : context.colors.primaryContainer,
          borderRadius: radius,
          border: Border.all(color: context.frisk.line, width: 1.5),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Expanded(
                  child: Align(
                    alignment: Alignment.centerLeft,
                    child: TextButton(
                      onPressed: () => _editPart(b),
                      style: TextButton.styleFrom(
                        padding: const EdgeInsets.symmetric(horizontal: 6),
                      ),
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        spacing: 8,
                        children: [
                          Flexible(
                            child: Column(
                              crossAxisAlignment: CrossAxisAlignment.start,
                              children: [
                                Kicker(name),
                                if (how.isNotEmpty)
                                  Text(how, style: context.small),
                              ],
                            ),
                          ),
                          Icon(Ic.edit, size: 15, color: context.frisk.muted),
                        ],
                      ),
                    ),
                  ),
                ),
                if (_blocks.length > 1) ...[
                  IconButton(
                    icon: const Icon(Ic.chevronUp),
                    tooltip: '${l.moveUp}: $name',
                    onPressed: at == 0 ? null : () => _movePart(b, -1),
                  ),
                  IconButton(
                    icon: const Icon(Ic.chevronDown),
                    tooltip: '${l.moveDown}: $name',
                    onPressed: at == _blocks.length - 1
                        ? null
                        : () => _movePart(b, 1),
                  ),
                ],
              ],
            ),
            if (b.rows.isNotEmpty)
              Material(
                color: context.frisk.soft,
                borderRadius: radius,
                clipBehavior: Clip.antiAlias,
                child: Column(
                  children: [
                    for (final (i, r) in b.rows.indexed) ...[
                      if (i > 0) const Divider(height: 1),
                      _Row(
                        r,
                        key: ObjectKey(r),
                        onTap: () => _editRow(r),
                        onStep: (d) => _step(r, d),
                        onDrop: (x, {required above}) =>
                            _drop(x, r, above: above),
                      ),
                    ],
                  ],
                ),
              )
            else
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
                child: Text(l.partEmpty, style: context.small),
              ),
            Wrap(
              spacing: 4,
              children: [
                TextButton.icon(
                  onPressed: () => _addExercise(b),
                  icon: const Icon(Ic.plus),
                  label: Text(l.addExercise),
                ),
                TextButton.icon(
                  onPressed: () => _addWords(b),
                  icon: const Icon(Ic.plus),
                  label: Text(l.addWords),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

/// A row: tapped to change it, dragged to another place (or Alt and the arrows).
class _Row extends StatelessWidget {
  const _Row(
    this.r, {
    super.key,
    required this.onTap,
    required this.onStep,
    required this.onDrop,
  });
  final _Edit r;
  final VoidCallback onTap;
  final ValueChanged<int> onStep;
  final void Function(_Edit, {required bool above}) onDrop;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final x = r.row;
    return Movable<_Edit>(
      data: r,
      label: x.title,
      onDrop: onDrop,
      child: Semantics(
        button: true,
        customSemanticsActions: {
          CustomSemanticsAction(label: l.moveUp): () => onStep(-1),
          CustomSemanticsAction(label: l.moveDown): () => onStep(1),
        },
        child: CallbackShortcuts(
          bindings: {
            const SingleActivator(LogicalKeyboardKey.arrowUp, alt: true): () =>
                onStep(-1),
            const SingleActivator(
              LogicalKeyboardKey.arrowDown,
              alt: true,
            ): () =>
                onStep(1),
          },
          child: InkWell(
            onTap: onTap,
            child: Container(
              constraints: const BoxConstraints(minHeight: 56),
              padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
              child: Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          [x.title, ?x.variant?.toLowerCase()].join(', '),
                          style: context.text.titleSmall!.copyWith(
                            fontSize: 16,
                          ),
                        ),
                        if (x.detail.isNotEmpty || x.note.isNotEmpty)
                          Text(
                            [
                              x.detail,
                              x.note,
                            ].where((t) => t.isNotEmpty).join(' · '),
                            style: context.small,
                          ),
                      ],
                    ),
                  ),
                  Icon(Ic.grip, size: 18, color: context.frisk.muted),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
