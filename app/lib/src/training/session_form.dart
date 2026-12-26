import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' show readNumber;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'set_form.dart';
import 'start_sheet.dart';
import 'trainer.dart';
import 'train_page.dart';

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
  List<WorkoutGroup> workouts,
});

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
  final _km = TextEditingController();
  final _minutes = TextEditingController();
  String? _activity, _workout;
  String _effort = 'ok';

  @override
  void initState() {
    super.initState();
    _read();
  }

  Future<void> _read() async {
    final got = (
      draft: await core.sessionDraft(id: widget.id, day: widget.day),
      activities: await core.activities(),
      workouts: await core.workouts(),
    );
    if (!mounted) return;
    final d = got.draft;
    setState(() {
      _is = got;
      _activity = d.activity;
      _workout = d.workout;
      _effort = d.effort;
      _title.text = d.title;
      _note.text = d.note;
      _km.text = numText(d.km);
      _minutes.text = '${d.minutes}';
    });
  }

  @override
  void dispose() {
    for (final c in [_title, _note, _km, _minutes]) {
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
          activity: _activity,
          workout: _workout,
          title: _title.text,
          minutes: _m,
          km: far || d.id != null ? readNumber(text: _km.text) : null,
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
    final seen = <String>{};
    final mine = [
      for (final g in got.workouts)
        for (final w in g.rows)
          if (seen.add(w.id)) w,
    ];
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
        if (isNew || _activity != null) ...[
          Field(
            l.whatDidYouDo,
            child: Select<(String, String)>(
              value: _workout != null
                  ? ('workout', _workout!)
                  : ('activity', _activity ?? ''),
              options: [
                for (final x in got.activities) (('activity', x.key), x.name),
                if (isNew)
                  for (final w in mine) (('workout', w.id), w.name),
              ],
              onChanged: (v) => setState(() {
                final (kind, id) = v;
                _activity = kind == 'activity' ? id : null;
                _workout = kind == 'workout' ? id : null;
                if (_workout != null) {
                  _minutes.text =
                      '${mine.firstWhere((x) => x.id == id).minutes}';
                }
              }),
            ),
          ),
          const SizedBox(height: 16),
        ],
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
          NumberField(controller: _km, label: '${l.howFar} (km)'),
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
            onPressed: _m > 0 ? _save : null,
            child: Text(isNew ? l.logIt : l.save),
          ),
        ),
      ],
    );
  }
}
