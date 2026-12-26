import 'dart:io';

import 'package:material_ui/material_ui.dart';

import '../files/deliver.dart';
import '../rust/api/app.dart' show shareName;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'exercise_page.dart';
import 'start_sheet.dart';
import 'trainer.dart';
import 'workout_editor.dart';

Future<void> openWorkout(BuildContext context, String id) =>
    pushPage(context, (_) => WorkoutPage(id: id));

/// "4 övningar".
String exercisesText(L10n l, int n) => l.nExercises(n);

/// A workout: its parts, what is in them, and "Starta".
class WorkoutPage extends StatelessWidget {
  const WorkoutPage({super.key, required this.id});
  final String id;

  Future<void> _copy(BuildContext context) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    String? to;
    await change(context, () async => to = await core.copyWorkout(id: id));
    if (to == null || !context.mounted) return;
    say(messenger, l.workoutCopied);
    await openWorkout(context, to!);
  }

  /// The workout in a file, for someone else with Frisk.
  Future<void> _share(BuildContext context, String name) async {
    final l = context.l10n;
    final messenger = ScaffoldMessenger.of(context);
    try {
      final done = await deliver(
        context,
        shareName(title: name),
        (path) => core.shareWorkout(id: id, path: path),
      );
      // on a phone the share sheet has said so itself
      if (done && !Platform.isIOS && !Platform.isAndroid) {
        say(messenger, l.workoutSaved);
      }
    } catch (e) {
      say(messenger, problem(l, e));
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    Widget fact(IconData icon, String text) => Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 7,
      children: [
        Icon(icon, size: 18, color: context.colors.primary),
        Text(text, style: context.text.titleSmall!.copyWith(fontSize: 16)),
      ],
    );
    return Loader<WorkoutView>(
      load: () => core.workout(id: id),
      builder: (context, w) => ListenableBuilder(
        listenable: Trainer.instance,
        builder: (context, _) => AppPage(
          part: Part.training,
          training: Training.workouts,
          maxWidth: 720,
          back: l.workoutsTab,
          tools: [
            PageTool(Ic.edit, l.edit, () => openWorkoutEditor(context, id)),
            PageTool.more(l.moreToDo, [
              Cmd(Ic.share, l.shareWorkout, () => _share(context, w.name)),
              Cmd(Ic.copy, l.makeCopy, () => _copy(context)),
              Cmd(
                Ic.trash,
                l.removeWorkout,
                () => takeAway(
                  context,
                  'workout',
                  id,
                  l.workoutRemoved(w.name),
                  leave: true,
                ),
                danger: true,
              ),
            ]),
          ],
          // with one going on the bar leads to it
          action: Trainer.instance.now != null
              ? null
              : PageAction(
                  l.start,
                  () => startWorkout(context, id),
                  icon: Ic.play,
                ),
          head: [
            if (w.photos.isNotEmpty) ...[
              ClipRRect(
                borderRadius: radius,
                child: AspectRatio(
                  aspectRatio: 1.7,
                  child: Photo(w.photos.first, pixels: 1400),
                ),
              ),
              const SizedBox(height: 14),
            ],
            if (w.groups.isNotEmpty) ...[
              Wrap(
                spacing: 6,
                runSpacing: 6,
                children: [for (final g in w.groups) Tag(g)],
              ),
              const SizedBox(height: 8),
            ],
            PageTitle(w.name),
            const SizedBox(height: 12),
            Container(
              padding: const EdgeInsets.symmetric(vertical: 12),
              decoration: BoxDecoration(
                border: Border.symmetric(
                  horizontal: BorderSide(color: context.frisk.line),
                ),
              ),
              child: Wrap(
                spacing: 18,
                runSpacing: 8,
                children: [
                  fact(Ic.clock, l.aboutMinutes('${w.minutes}')),
                  if (w.exercises > 0)
                    fact(Ic.dumbbell, exercisesText(l, w.exercises)),
                  if (w.lastDay != null)
                    fact(Ic.history, agoText(l, w.lastDay)),
                ],
              ),
            ),
            if (w.note.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 14),
                child: Text(w.note),
              ),
          ],
          children: [
            for (final (i, p) in w.parts.indexed) ...[
              if (p.name.isNotEmpty || p.text.isNotEmpty)
                Padding(
                  padding: const EdgeInsets.only(top: 22, bottom: 4),
                  child: Wrap(
                    spacing: 10,
                    runSpacing: 4,
                    crossAxisAlignment: WrapCrossAlignment.center,
                    children: [
                      if (p.name.isNotEmpty)
                        Semantics(
                          header: true,
                          child: Text(p.name, style: context.text.titleMedium),
                        ),
                      if (p.text.isNotEmpty)
                        Tag(p.text, soft: true, plain: true),
                    ],
                  ),
                )
              else
                SizedBox(height: i == 0 ? 6 : 22),
              for (final r in p.rows) WorkoutLineRow(r),
            ],
          ],
        ),
      ),
    );
  }
}

/// A row of a workout: an exercise, its picture and how much of it; or just words.
class WorkoutLineRow extends StatelessWidget {
  const WorkoutLineRow(this.r, {super.key, this.bare = false});
  final WorkoutLine r;

  /// In a file still: no picture, and nowhere to go.
  final bool bare;

  @override
  Widget build(BuildContext context) => Hit(
    leading: bare ? null : ExerciseIcon(r.photo, words: r.exercise == null),
    title: r.title,
    detail: [r.detail, r.note].where((x) => x.isNotEmpty).join(' · '),
    goes: r.exercise != null,
    onTap: r.exercise == null ? null : () => openExercise(context, r.exercise!),
  );
}

/// An exercise's photo, or a green tile.
class ExerciseIcon extends StatelessWidget {
  const ExerciseIcon(this.photo, {super.key, this.words = false});
  final PhotoView? photo;

  /// Not an exercise.
  final bool words;

  @override
  Widget build(BuildContext context) => ClipRRect(
    borderRadius: BorderRadius.circular(9),
    child: SizedBox.square(
      dimension: 44,
      child: photo != null
          ? Photo(photo, pixels: 132)
          : ColoredBox(
              color: words
                  ? context.frisk.soft
                  : context.colors.primaryContainer,
              child: Icon(
                words ? Ic.notebook : Ic.dumbbell,
                size: 20,
                color: words ? context.frisk.muted : context.colors.primary,
              ),
            ),
    ),
  );
}
