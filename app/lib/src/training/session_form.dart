import 'package:material_ui/material_ui.dart';

import '../lists/item_sheet.dart' show Picked;
import '../rust/api/app.dart' show readNumber;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'exercise_page.dart' show agoText;
import 'set_form.dart';
import 'start_sheet.dart';
import 'trainer.dart';
import 'train_page.dart';
import 'workout_page.dart' show exercisesText;

/// Changes what was logged.
Future<void> openSessionForm(BuildContext context, String id) =>
    showAppSheet<void>(
      context,
      (_) => SessionFields(id: id, day: today()),
      title: context.l10n.editSession,
      width: 440,
    );

typedef _Asked = ({
  SessionDraft draft,
  List<ActivityView> activities,
  List<WorkoutRow> workouts,
});

/// In the place of an activity: one of my workouts, to be found by its name.
const _aWorkout = '';

/// Something done without the app: what, for how long, and how hard. In "Logga", with a way
/// to start a workout over it.
class SessionFields extends StatefulWidget {
  const SessionFields({super.key, this.id, required this.day, this.onDone});
  final String? id;
  final String day;

  /// Logged.
  final VoidCallback? onDone;

  @override
  State<SessionFields> createState() => _SessionFieldsState();
}

class _SessionFieldsState extends State<SessionFields> {
  _Asked? _is;
  final _title = TextEditingController(), _note = TextEditingController();
  final _far = TextEditingController(), _q = TextEditingController();
  final _minutes = TextEditingController();
  String _activity = _aWorkout, _unit = 'km', _effort = 'ok';
  WorkoutRow? _workout;

  @override
  void initState() {
    super.initState();
    _read();
  }

  Future<void> _read() async {
    final all = <String, WorkoutRow>{
      for (final g in await core.workouts())
        for (final w in g.rows) w.id: w,
    }.values.toList();
    // the one done last first; those never done as they stand
    final order = {for (final (i, w) in all.indexed) w.id: i};
    all.sort((a, b) {
      final by = (b.lastDay ?? '').compareTo(a.lastDay ?? '');
      return by != 0 ? by : order[a.id]!.compareTo(order[b.id]!);
    });
    final got = (
      draft: await core.sessionDraft(id: widget.id, day: widget.day),
      activities: await core.activities(),
      workouts: all,
    );
    if (!mounted) return;
    final d = got.draft;
    setState(() {
      _is = got;
      _activity = d.activity ?? _aWorkout;
      _unit = d.unit;
      _effort = d.effort;
      _title.text = d.title;
      _note.text = d.note;
      _far.text = numText(d.distance);
      _minutes.text = '${d.minutes}';
    });
  }

  @override
  void dispose() {
    for (final c in [_title, _note, _far, _q, _minutes]) {
      c.dispose();
    }
    super.dispose();
  }

  int get _m => readNumber(text: _minutes.text)?.round() ?? 0;

  Future<void> _save() async {
    final d = _is!.draft;
    final far =
        _is!.activities.where((a) => a.key == _activity).firstOrNull?.far ??
        false;
    final ok = await change(
      context,
      () => core.saveSession(
        draft: SessionDraft(
          id: d.id,
          day: d.day,
          activity: _activity == _aWorkout ? null : _activity,
          workout: _workout?.id ?? d.workout,
          title: _title.text,
          minutes: _m,
          distance: far || d.id != null ? readNumber(text: _far.text) : null,
          unit: _unit,
          effort: _effort,
          note: _note.text,
        ),
      ),
    );
    if (!ok || !mounted) return;
    Navigator.pop(context);
    widget.onDone?.call();
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final got = _is;
    if (got == null) return const SizedBox(height: 240);
    final isNew = widget.id == null;
    final a = got.activities.where((a) => a.key == _activity).firstOrNull;
    final pass = _activity == _aWorkout;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (isNew) ...[
          OutlinedButton.icon(
            onPressed: () => Trainer.instance.now == null
                ? openStart(context)
                : leaveFor(context, openTraining),
            icon: const Icon(Ic.play),
            label: Text(
              Trainer.instance.now == null ? l.startWorkout : l.toTheWorkout,
            ),
          ),
          Heading(l.alreadyDone, top: 20),
        ],
        if (isNew || !pass) ...[
          Field(
            l.whatDidYouDo,
            child: Select<String>(
              value: _activity,
              options: [
                if (isNew && got.workouts.isNotEmpty) (_aWorkout, l.aWorkout),
                for (final x in got.activities) (x.key, x.name),
              ],
              onChanged: (k) => setState(() {
                _activity = k;
                _workout = null;
                _q.clear();
              }),
            ),
          ),
          const SizedBox(height: 16),
        ],
        if (isNew && pass) ..._which(context, got.workouts),
        // first which one it was
        if (!isNew || !pass || _workout != null) ...[
          AmountRow(
            controller: _minutes,
            label: l.howLong,
            units: const [(null, 'min')],
            onChanged: () => setState(() {}),
            onStep: (d) => setState(() {
              final by = _m + (d > 0 ? 1 : -1) * 5;
              _minutes.text = '${by < 5 ? 5 : by}';
            }),
          ),
          const SizedBox(height: 16),
          Field(
            l.howHard,
            child: EffortPick(_effort, (e) => setState(() => _effort = e)),
          ),
          if (a?.far ?? false) ...[
            const SizedBox(height: 16),
            DistanceRow(
              controller: _far,
              unit: _unit,
              onUnit: (u) => setState(() => _unit = u),
            ),
          ],
        ],
        if (_activity == 'other' || !isNew) ...[
          const SizedBox(height: 16),
          TextBox(
            controller: _title,
            label: l.whatWasIt,
            hint: l.whatWasItHint,
          ),
        ],
        if (!isNew) ...[
          const SizedBox(height: 16),
          TextBox(
            controller: _note,
            label: l.trainingNote,
            minLines: 2,
            maxLines: 5,
          ),
        ],
        SheetActions(
          main: FilledButton(
            onPressed: _m > 0 && (!isNew || !pass || _workout != null)
                ? _save
                : null,
            child: Text(isNew ? l.logIt : l.save),
          ),
        ),
      ],
    );
  }

  /// Which of my workouts: some to begin with, the rest by searching.
  List<Widget> _which(BuildContext context, List<WorkoutRow> all) {
    final l = context.l10n;
    final w = _workout;
    if (w != null) {
      return [
        Picked(
          icon: Ic.dumbbell,
          title: w.name,
          detail: exercisesText(l, w.exercises),
          onChange: () => setState(() => _workout = null),
        ),
        const SizedBox(height: 16),
      ];
    }
    final words = _q.text.toLowerCase().split(' ');
    final hits = [
      for (final x in all)
        if (words.every(x.name.toLowerCase().contains)) x,
    ];
    return [
      Field(
        l.whichWorkout,
        child: SearchField(
          controller: _q,
          hint: l.workoutSearch,
          onChanged: (_) => setState(() {}),
        ),
      ),
      const SizedBox(height: 6),
      if (hits.isEmpty)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 8),
          child: Text(l.nothingFound(_q.text), style: context.small),
        ),
      for (final x in hits.take(4))
        Hit(
          title: x.name,
          detail: agoText(l, x.lastDay),
          value: l.minutes('${x.minutes}'),
          onTap: () => setState(() {
            _workout = x;
            _minutes.text = '${x.minutes}';
          }),
        ),
      const SizedBox(height: 16),
    ];
  }
}
