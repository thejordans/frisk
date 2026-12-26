import 'package:material_ui/material_ui.dart';

import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'exercise_page.dart';
import 'session_form.dart';
import 'set_form.dart';
import 'workout_page.dart';

Future<void> openSession(BuildContext context, String id) =>
    pushPage(context, (_) => SessionPage(id: id));

/// "1:05 h", "48 min".
String durationText(L10n l, int minutes) => minutes < 60
    ? l.minutes('$minutes')
    : l.hoursMin('${minutes ~/ 60}', '${minutes % 60}');

String kmText(double meters) => '${numText((meters / 10).round() / 100)} km';

/// Something trained, as it was: every set can be corrected.
class SessionPage extends StatelessWidget {
  const SessionPage({super.key, required this.id});
  final String id;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<SessionView>(
      load: () => core.session(id: id),
      builder: (context, s) {
        String? part;
        return AppPage(
          part: Part.log,
          maxWidth: 640,
          back: l.navLog,
          title: s.title,
          sub: Text(
            [
              longDay(l, s.day),
              if (s.effort != null) effortName(l, s.effort!).toLowerCase(),
            ].join(' · '),
            style: context.muted,
          ),
          tools: [
            PageTool(Ic.edit, l.edit, () => openSessionForm(context, id)),
            PageTool.more(l.moreToDo, [
              if (s.workout != null)
                Cmd(
                  Ic.dumbbell,
                  l.showWorkout,
                  () => openWorkout(context, s.workout!),
                ),
              Cmd(
                Ic.trash,
                l.removeSession,
                () => takeAway(
                  context,
                  'session',
                  id,
                  l.sessionRemoved(s.title),
                  leave: true,
                ),
                danger: true,
              ),
            ]),
          ],
          children: [
            Row(
              spacing: 8,
              children: [
                for (final (value, name) in [
                  (
                    durationText(l, (s.seconds / 60).round().clamp(1, 1 << 20)),
                    l.timeWord.toLowerCase(),
                  ),
                  if (s.sets > 0) ('${s.sets}', l.sets),
                  if (s.kg != null) (n0(s.kg!), l.kgLifted),
                  if (s.meters != null)
                    (kmText(s.meters!), l.distance.toLowerCase()),
                  if (s.kcal != null) (l.about(n0(s.kcal!)), 'kcal'),
                ])
                  Expanded(child: Figure(value, name)),
              ],
            ),
            if (s.kcal != null)
              Padding(
                padding: const EdgeInsets.only(top: 6),
                child: Why(
                  l.kcalNotAdded,
                  title: l.kcalFromTraining,
                  more: l.kcalFromTrainingHelp,
                ),
              ),
            if (s.note.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 12),
                child: Text(s.note),
              ),
            const SizedBox(height: 10),
            for (final r in s.rows) ...[
              if (r.section != part && (part = r.section).isNotEmpty)
                Padding(
                  padding: const EdgeInsets.only(top: 18, bottom: 2),
                  child: Kicker(r.section),
                ),
              _Line(r),
            ],
          ],
        );
      },
    );
  }
}

class _Line extends StatelessWidget {
  const _Line(this.r);
  final SessionLine r;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final title = [r.title, ?r.variant?.toLowerCase()].join(', ');
    return Hit(
      title: title,
      detail: r.text,
      goes: r.exercise != null || r.text.isNotEmpty,
      onTap: r.text.isEmpty
          ? null
          : () => showAppSheet<void>(
              context,
              (context) => Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  for (final s in r.sets)
                    Hit(
                      title: l.setN('${s.nr}'),
                      detail: s.values.warm ? l.warmUpSet : '',
                      value: s.text,
                      goes: true,
                      onTap: () => _change(context, title, s),
                    ),
                  if (r.exercise case final id?)
                    Hit(
                      accent: true,
                      last: true,
                      title: l.aboutExercise,
                      goes: true,
                      onTap: () =>
                          leaveFor(context, (page) => openExercise(page, id)),
                    ),
                ],
              ),
              title: title,
              width: 420,
            ),
    );
  }

  Future<void> _change(BuildContext context, String title, SessionSet s) =>
      showAppSheet<void>(
        context,
        (inner) => SetForm(
          count: s.count,
          body: s.body,
          sides: s.sides,
          values: s.values,
          onSave: (v) async {
            final ok = await change(
              inner,
              () => core.changeSet(id: s.id, values: v),
            );
            // the list under it is of before
            if (ok && inner.mounted) leaveFor(inner, (_) {});
            return false;
          },
          onRemove: () async {
            await takeAway(inner, 'session_set', s.id, context.l10n.setRemoved);
            if (inner.mounted) leaveFor(inner, (_) {});
          },
        ),
        title: '$title, ${context.l10n.setN('${s.nr}').toLowerCase()}',
        width: 420,
      );
}
