import 'package:material_ui/material_ui.dart';

import '../library/pick_grocery.dart';
import '../rust/api/training.dart' as core;
import '../ui/widgets.dart';
import 'exercise_editor.dart';

/// Finds an exercise: its id, or null. `near`: those most like this one first. One that
/// isn't there can be made on the way.
Future<String?> pickExercise(
  BuildContext context, {
  required String title,
  String? near,
}) => pickOne(
  context,
  title: title,
  hint: context.l10n.exerciseSearch,
  autofocus: near == null,
  find: (q) async => [
    for (final e in await core.findExercises(q: q, near: near))
      (id: e.id, name: e.name, detail: e.detail, value: ''),
  ],
  last: (context, q) => Hit(
    accent: true,
    last: true,
    icon: Ic.plus,
    title: q.isEmpty ? context.l10n.newExercise : context.l10n.makeNamed(q),
    onTap: () async {
      final id = await openExerciseEditor(context, null, name: q);
      if (id != null && context.mounted) Navigator.pop(context, id);
    },
  ),
);
