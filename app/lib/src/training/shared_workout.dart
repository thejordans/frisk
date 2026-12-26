import 'package:material_ui/material_ui.dart';

import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'workout_page.dart';

/// The workout someone sent, and "Lägg till". Opens it once it is added.
Future<void> showSharedWorkout(
  BuildContext context,
  String path,
  SharedWorkout w,
) async {
  final id = await showAppSheet<String>(
    context,
    (_) => _Shared(path, w),
    title: w.name,
    sub: context.l10n.sharedWorkout,
    scroll: false,
  );
  if (id != null && context.mounted) await openWorkout(context, id);
}

class _Shared extends StatefulWidget {
  const _Shared(this.path, this.workout);
  final String path;
  final SharedWorkout workout;

  @override
  State<_Shared> createState() => _SharedState();
}

class _SharedState extends State<_Shared> {
  bool _busy = false;
  String? _wrong;

  Future<void> _add() async {
    final l = context.l10n;
    setState(() => _busy = true);
    try {
      final id = await core.addSharedWorkout(path: widget.path);
      Changes.instance.bump();
      if (mounted) Navigator.pop(context, id);
    } catch (e) {
      if (mounted) {
        setState(() {
          _busy = false;
          _wrong = problem(l, e);
        });
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final w = widget.workout;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Flexible(
          child: SingleChildScrollView(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (w.photo != null)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: ClipRRect(
                      borderRadius: radius,
                      child: SizedBox(
                        height: 180,
                        child: Photo(w.photo, pixels: 1200),
                      ),
                    ),
                  ),
                if (w.note.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 10),
                    child: Text(w.note),
                  ),
                Padding(
                  padding: const EdgeInsets.only(top: 6),
                  child: Text(
                    l.aboutMinutes('${w.minutes}'),
                    style: context.small,
                  ),
                ),
                for (final p in w.parts) ...[
                  if (p.name.isNotEmpty || p.text.isNotEmpty)
                    Heading(
                      [p.name, p.text].where((x) => x.isNotEmpty).join(' · '),
                    )
                  else
                    const SizedBox(height: 12),
                  for (final r in p.rows) WorkoutLineRow(r, bare: true),
                ],
                if (w.exercises.isNotEmpty)
                  Padding(
                    padding: const EdgeInsets.only(top: 12),
                    child: Text(
                      l.newExercisesCome(w.exercises.join(', ')),
                      style: context.small,
                    ),
                  ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 14),
        if (_wrong != null)
          Padding(
            padding: const EdgeInsets.only(bottom: 10),
            child: Notice(_wrong!, error: true),
          ),
        if (w.here) ...[Text(l.workoutHere), const SizedBox(height: 10)],
        FilledButton(
          onPressed: _busy ? null : _add,
          child: Text(w.here ? l.addBeside : l.addSharedWorkout),
        ),
      ],
    );
  }
}
