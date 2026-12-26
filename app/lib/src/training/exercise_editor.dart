import 'package:material_ui/material_ui.dart';

import '../photos/photos_field.dart';
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/form_page.dart';
import '../ui/widgets.dart';
import 'set_form.dart' show capital;

/// Changes an exercise (null: a new one, called `name`). Returns its id when saved.
Future<String?> openExerciseEditor(
  BuildContext context,
  String? id, {
  String name = '',
}) async {
  final ExerciseDraft d;
  final ExerciseChoices c;
  try {
    d = await core.exerciseDraft(id: id);
    c = await core.exerciseChoices();
  } catch (e) {
    if (context.mounted) {
      say(ScaffoldMessenger.of(context), problem(context.l10n, e));
    }
    return null;
  }
  if (!context.mounted) return null;
  return openForm<String>(context, (_) => _ExerciseEditor(d, c, name));
}

class _ExerciseEditor extends StatefulWidget {
  const _ExerciseEditor(this.d, this.choices, this.called);
  final ExerciseDraft d;
  final ExerciseChoices choices;
  final String called;

  @override
  State<_ExerciseEditor> createState() => _ExerciseEditorState();
}

class _ExerciseEditorState extends State<_ExerciseEditor> {
  ExerciseDraft get _d => widget.d;
  late final _name = TextEditingController(
    text: _d.name.isEmpty ? widget.called : _d.name,
  );
  late final _how = TextEditingController(text: _d.how);
  late final _link = TextEditingController(text: _d.link);
  late final _aim = TextEditingController(text: _d.aim);
  final _variant = TextEditingController();
  late String _count = _d.count;
  late bool _body = _d.body, _sides = _d.sides;
  late final _groups = [..._d.groups];
  late final _main = [..._d.main], _also = [..._d.also];
  late final _variants = [..._d.variants];
  late List<DraftPhoto> _photos = _d.photos;
  bool _busy = false;

  @override
  void dispose() {
    for (final c in [_name, _how, _link, _aim, _variant]) {
      c.dispose();
    }
    super.dispose();
  }

  String _state() => [
    for (final c in [_name, _how, _link, _aim]) c.text,
    '$_count $_body $_sides',
    _groups.join('|'),
    _main.join('|'),
    _also.join('|'),
    _variants.join('|'),
    for (final p in _photos)
      '${p.id} ${p.blob} ${p.quarterTurns} ${p.crop?.x} ${p.crop?.y} ${p.crop?.w} ${p.crop?.h}',
  ].join('\u0000');

  void _addVariant() => setState(() {
    final v = _variant.text.trim();
    if (v.isEmpty) return;
    if (!_variants.any((x) => x.toLowerCase() == v.toLowerCase())) {
      _variants.add(v);
    }
    _variant.clear();
  });

  /// Once: what it trains most. Twice: also. A third time: not at all.
  void _muscle(String key) => setState(() {
    if (_main.remove(key)) {
      _also.add(key);
    } else if (!_also.remove(key)) {
      _main.add(key);
    }
  });

  Future<void> _save() async {
    _addVariant();
    setState(() => _busy = true);
    String? id;
    await change(context, () async {
      id = await core.saveExercise(
        draft: ExerciseDraft(
          id: _d.id,
          name: _name.text,
          how: _how.text,
          link: _link.text,
          count: _count,
          body: _body,
          sides: _sides,
          aim: _aim.text,
          groups: _groups,
          main: _main,
          also: _also,
          variants: _variants,
          photos: _photos,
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
      training: Training.exercises,
      back: isNew ? l.exercisesTab : _d.name,
      title: isNew ? l.newExercise : l.editExercise,
      state: _state,
      onSave: _busy ? null : _save,
      children: [
        TextBox(controller: _name, label: l.fName, autofocus: isNew),
        gap,
        Field(
          l.whatCounts,
          child: Chips(
            children: [
              for (final (k, name) in [
                ('reps', l.reps),
                ('time', l.timeWord),
                ('distance', l.distance),
              ])
                Pick(
                  capital(name),
                  on: _count == k,
                  onTap: () => setState(() => _count = k),
                ),
            ],
          ),
        ),
        const SizedBox(height: 12),
        CheckRow(
          l.bodyWeight,
          help: l.bodyWeightHelp,
          on: _body,
          onChanged: (on) => setState(() => _body = on),
        ),
        CheckRow(
          l.oneSide,
          help: l.oneSideHelp,
          on: _sides,
          onChanged: (on) => setState(() => _sides = on),
        ),
        gap,
        AimField(
          controller: _aim,
          count: _count,
          ranges: widget.choices.ranges,
          label: l.usualAim,
          onChanged: () => setState(() {}),
        ),
        gap,
        Field(
          l.groups,
          hint: l.groupsHelp,
          child: GroupsField(
            known: widget.choices.groups,
            on: _groups,
            onChanged: () => setState(() {}),
          ),
        ),
        gap,
        Field(
          l.muscles,
          hint: l.musclesHelp,
          child: Chips(
            children: [
              for (final m in widget.choices.muscles)
                Pick(
                  _also.contains(m.key) ? l.alsoMuscle(m.name) : m.name,
                  on: _main.contains(m.key) || _also.contains(m.key),
                  onTap: () => _muscle(m.key),
                ),
            ],
          ),
        ),
        FormHead(l.howTo),
        TextBox(
          controller: _how,
          hint: l.howToHint,
          minLines: 4,
          maxLines: null,
          keyboard: TextInputType.multiline,
        ),
        gap,
        TextBox(
          controller: _link,
          label: l.linkLabel,
          hint: 'youtube.com/…',
          keyboard: TextInputType.url,
          capitals: TextCapitalization.none,
        ),
        FormHead(l.photosTitle),
        PhotosField(
          photos: _photos,
          onChanged: (p) => setState(() => _photos = p),
        ),
        FormHead(l.variants),
        Text(l.variantsHelp, style: context.small),
        const SizedBox(height: 10),
        if (_variants.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Chips(
              children: [
                for (final v in _variants)
                  InputChip(
                    label: Text(v),
                    deleteIcon: const Icon(Ic.close, size: 15),
                    deleteButtonTooltipMessage: l.remove,
                    onDeleted: () => setState(() => _variants.remove(v)),
                  ),
              ],
            ),
          ),
        AddWord(controller: _variant, hint: l.newVariant, onAdd: _addVariant),
      ],
    );
  }
}

/// A word to add to a row of chips: a field and a round +.
class AddWord extends StatelessWidget {
  const AddWord({
    super.key,
    required this.controller,
    required this.hint,
    required this.onAdd,
  });
  final TextEditingController controller;
  final String hint;
  final VoidCallback onAdd;

  @override
  Widget build(BuildContext context) => Align(
    alignment: Alignment.centerLeft,
    child: ConstrainedBox(
      constraints: const BoxConstraints(maxWidth: 420),
      child: Row(
        spacing: 8,
        children: [
          Expanded(
            child: TextBox(
              controller: controller,
              hint: hint,
              onSubmitted: (_) => onAdd(),
            ),
          ),
          RoundStep(
            icon: Ic.plusBold,
            label: '${context.l10n.add}: $hint',
            size: 44,
            onTap: onAdd,
          ),
        ],
      ),
    ),
  );
}

/// The groups something is in: Frisk's and one's own, and a new one.
class GroupsField extends StatefulWidget {
  const GroupsField({
    super.key,
    required this.known,
    required this.on,
    required this.onChanged,
  });
  final List<String> known;

  /// Changed in place.
  final List<String> on;
  final VoidCallback onChanged;

  @override
  State<GroupsField> createState() => _GroupsFieldState();
}

class _GroupsFieldState extends State<GroupsField> {
  final _new = TextEditingController();
  late final _all = <String>{...widget.known, ...widget.on}.toList();

  @override
  void dispose() {
    _new.dispose();
    super.dispose();
  }

  void _add() {
    final g = _new.text.trim();
    if (g.isEmpty) return;
    final same = _all.where((x) => x.toLowerCase() == g.toLowerCase());
    final name = same.firstOrNull ?? g[0].toUpperCase() + g.substring(1);
    setState(() {
      if (!_all.contains(name)) _all.add(name);
      if (!widget.on.contains(name)) widget.on.add(name);
      _new.clear();
    });
    widget.onChanged();
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: 10,
    children: [
      Chips(
        children: [
          for (final g in _all)
            Pick(
              g,
              on: widget.on.contains(g),
              onTap: () {
                widget.on.contains(g) ? widget.on.remove(g) : widget.on.add(g);
                setState(() {});
                widget.onChanged();
              },
            ),
        ],
      ),
      AddWord(controller: _new, hint: context.l10n.newGroup, onAdd: _add),
    ],
  );
}

/// What to aim for in a set: written, or one of the ranges.
class AimField extends StatelessWidget {
  const AimField({
    super.key,
    required this.controller,
    required this.count,
    required this.ranges,
    required this.label,
    required this.onChanged,
  });
  final TextEditingController controller;
  final String count, label;
  final List<String> ranges;
  final VoidCallback onChanged;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            Text(label, style: context.text.titleSmall!.copyWith(fontSize: 14)),
            Info(l.aimTitle, l.aimHelp),
          ],
        ),
        Semantics(
          label: label,
          child: TextBox(
            controller: controller,
            hint: switch (count) {
              'time' => '30–60 s',
              'distance' => '2 km',
              _ => '8–12',
            },
            capitals: TextCapitalization.none,
            onChanged: (_) => onChanged(),
          ),
        ),
        const SizedBox(height: 10),
        Chips(
          children: [
            for (final r in switch (count) {
              'time' => ['10–30 s', '30–60 s', '1–2 min', '5 min'],
              'distance' => ['400 m', '1 km', '2 km', '5 km'],
              _ => [...ranges, 'max'],
            })
              Pick(
                r,
                on: controller.text.trim() == r,
                onTap: () {
                  controller.text = r;
                  onChanged();
                },
              ),
          ],
        ),
      ],
    );
  }
}
