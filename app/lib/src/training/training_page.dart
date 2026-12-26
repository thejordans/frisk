import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../files/incoming.dart' show openRecipeFile;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/movable.dart';
import '../ui/search_head.dart';
import '../ui/widgets.dart';
import 'exercise_editor.dart';
import 'exercise_page.dart';
import 'reminder.dart';
import 'start_sheet.dart';
import 'trainer.dart';
import 'workout_editor.dart';
import 'workout_page.dart';

String trainingName(L10n l, Training t) => switch (t) {
  Training.workouts => l.workoutsTab,
  Training.exercises => l.exercisesTab,
};

/// Träning: my workouts and the exercises, with one search.
class TrainingPage extends StatelessWidget {
  const TrainingPage({super.key});

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: Frame.instance.tabs[Part.training]!,
    builder: (context, at, _) =>
        Kept(at: at, children: const [_Workouts(), _Exercises()]),
  );
}

/// What is searched for in Träning: the same in both its parts.
class TrainingQuery extends ChangeNotifier {
  TrainingQuery._() {
    text.addListener(_typed);
    Changes.instance.addListener(_find);
  }
  static final instance = TrainingQuery._();

  final text = TextEditingController();
  String q = '';
  int _turn = 0;
  TrainingSearch? found;

  /// Only this part of what was found.
  Training? only;

  bool get on => q.isNotEmpty;

  void _typed() {
    final now = text.text.trim();
    if (now == q) return;
    q = now;
    if (q.isEmpty) only = found = null;
    notifyListeners();
    _find();
  }

  Future<void> _find() async {
    final turn = ++_turn;
    if (!on) return;
    final f = await core.trainingSearch(q: q);
    if (turn != _turn) return;
    found = f;
    notifyListeners();
  }

  void show(Training? t) {
    only = t;
    notifyListeners();
  }

  void clear() => text.clear();
}

/// A part of Träning: the search and the parts over it, what is found in its place while
/// something is searched for, and "Starta".
class _TrainingFrame extends StatelessWidget {
  const _TrainingFrame(this.part, {required this.children});
  final Training part;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final query = TrainingQuery.instance;
    final narrow = context.narrow;
    return ListenableBuilder(
      listenable: Listenable.merge([
        query,
        Frame.instance.folded,
        Trainer.instance,
      ]),
      builder: (context, _) {
        final search = SearchField(
          controller: query.text,
          hint: l.trainingSearch,
          onChanged: (_) {},
        );
        final tabs = PageTabs(
          names: [for (final t in Training.values) trainingName(l, t)],
          at: query.on ? query.only?.index : part.index,
          counts: [
            if (query.found case final f? when query.on) ...[
              f.workouts.length,
              f.exercises.length,
            ],
          ],
          onTap: (i) {
            final t = Training.values[i];
            if (query.on) return query.show(query.only == t ? null : t);
            Frame.instance.tabs[Part.training]!.value = i;
          },
        );
        final more = [
          Cmd(Ic.clock, l.onlyClock, () => openClock(context)),
          Cmd(Ic.settings, l.restByReps, () => openRests(context)),
          if (Reminder.possible)
            Cmd(Ic.bell, l.reminder, () => openReminder(context)),
          Cmd(Ic.upload, l.openSentWorkout, () => openRecipeFile(context)),
        ];
        final going = Trainer.instance.now != null;
        return AppPage(
          part: Part.training,
          training: part,
          title: narrow
              ? null
              : query.on
              ? l.navTraining
              : trainingName(l, part),
          bar: !narrow
              ? null
              : SliverPersistentHeader(
                  pinned: true,
                  delegate: SearchHead(
                    safe: MediaQuery.viewPaddingOf(context).top,
                    title: l.navTraining,
                    more: more,
                    moreLabel: l.moreToDo,
                    search: search,
                    tabs: tabs,
                  ),
                ),
          tools: narrow ? const [] : [PageTool.more(l.moreToDo, more)],
          // with one going on the bar leads to it
          action: going
              ? null
              : PageAction(l.start, () => openStart(context), icon: Ic.play),
          head: [
            if (!narrow) ...[
              Align(
                alignment: Alignment.centerLeft,
                child: ConstrainedBox(
                  constraints: const BoxConstraints(maxWidth: 620),
                  child: search,
                ),
              ),
              const SizedBox(height: 18),
              if (Frame.instance.folded.value || query.on) ...[
                Align(alignment: Alignment.centerLeft, child: tabs),
                const SizedBox(height: 12),
              ],
            ],
          ],
          children: query.on ? [_Results(query)] : children,
        );
      },
    );
  }
}

/// A heading with a + after it, as the meals in Logg.
class _PlusHead extends StatelessWidget {
  const _PlusHead(this.text, this.label, this.onTap);
  final String text, label;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 4, bottom: 2),
    child: Row(
      spacing: 6,
      children: [
        Flexible(
          child: Semantics(
            header: true,
            child: Text(
              text,
              style: context.text.titleMedium!.copyWith(fontSize: 19),
            ),
          ),
        ),
        IconButton(icon: const Icon(Ic.plus), tooltip: label, onPressed: onTap),
      ],
    ),
  );
}

class _Workouts extends StatelessWidget {
  const _Workouts();

  static Future<void> _new(BuildContext context) async {
    final id = await openWorkoutEditor(context, null);
    if (id != null && context.mounted) await openWorkout(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<List<WorkoutGroup>>(
      load: core.workouts,
      builder: (context, groups) => _TrainingFrame(
        Training.workouts,
        children: [
          _PlusHead(l.myWorkouts, l.newWorkout, () => _new(context)),
          if (groups.isEmpty)
            Empty(
              icon: Ic.dumbbell,
              title: l.noWorkouts,
              help: l.noWorkoutsHelp,
              action: OutlinedButton.icon(
                onPressed: () => _new(context),
                icon: const Icon(Ic.plus),
                label: Text(l.newWorkout),
              ),
            ),
          for (final g in groups) ...[
            if (g.name.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 16, bottom: 2),
                child: Kicker(g.name),
              ),
            for (final (i, w) in g.rows.indexed)
              _Dragged(groups, g, i, key: ValueKey('${g.name} ${w.id}')),
          ],
        ],
      ),
    );
  }
}

/// A workout among the others of its group: dragged to another place (press and hold on a
/// touch screen), with Alt and the arrows, or by a screen reader.
class _Dragged extends StatelessWidget {
  const _Dragged(this.all, this.group, this.at, {super.key});
  final List<WorkoutGroup> all;
  final WorkoutGroup group;
  final int at;

  void _put(BuildContext context, String id, {required bool above}) {
    final to = group.rows[at].id;
    if (id == to) return;
    // one order for all of them: a workout may be in more than one group
    final ids = <String>{
      for (final g in all)
        for (final w in g.rows) w.id,
    }.toList()..remove(id);
    ids.insert(ids.indexOf(to) + (above ? 0 : 1), id);
    change(context, () => core.orderWorkouts(ids: ids));
  }

  /// Past the one above or below it.
  void _step(BuildContext context, int by) {
    final other = group.rows.elementAtOrNull(at + by);
    if (other == null || at + by < 0) return;
    _Dragged(
      all,
      group,
      at + by,
    )._put(context, group.rows[at].id, above: by < 0);
  }

  @override
  Widget build(BuildContext context) {
    final w = group.rows[at], l = context.l10n;
    return Semantics(
      customSemanticsActions: {
        if (at > 0)
          CustomSemanticsAction(label: l.moveUp): () => _step(context, -1),
        if (at < group.rows.length - 1)
          CustomSemanticsAction(label: l.moveDown): () => _step(context, 1),
      },
      child: CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.arrowUp, alt: true): () =>
              _step(context, -1),
          const SingleActivator(LogicalKeyboardKey.arrowDown, alt: true): () =>
              _step(context, 1),
        },
        child: Movable<String>(
          data: w.id,
          label: w.name,
          accepts: (id) => group.rows.any((x) => x.id == id),
          onDrop: (id, {required above}) => _put(context, id, above: above),
          child: WorkoutTile(w),
        ),
      ),
    );
  }
}

/// A workout in a list: how long it takes, and how long ago it was.
class WorkoutTile extends StatelessWidget {
  const WorkoutTile(this.w, {super.key});
  final WorkoutRow w;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Hit(
      leading: w.photo == null ? null : ExerciseIcon(w.photo),
      title: w.name,
      detail: [
        exercisesText(l, w.exercises),
        if (w.lastDay != null) agoText(l, w.lastDay),
      ].join(' · '),
      value: l.minutes('${w.minutes}'),
      goes: true,
      onTap: () => openWorkout(context, w.id),
    );
  }
}

class ExerciseTile extends StatelessWidget {
  const ExerciseTile(this.e, {super.key});
  final ExerciseRow e;

  @override
  Widget build(BuildContext context) => Hit(
    leading: ExerciseIcon(e.photo),
    title: e.name,
    detail: e.detail,
    value: agoText(context.l10n, e.lastDay),
    goes: true,
    onTap: () => openExercise(context, e.id),
  );
}

class _Exercises extends StatefulWidget {
  const _Exercises();

  @override
  State<_Exercises> createState() => _ExercisesState();
}

class _ExercisesState extends State<_Exercises> {
  /// Of my own, until all are asked for.
  static const _few = 8;
  bool _all = false;
  final _open = <String>{};

  Future<void> _new() async {
    final id = await openExerciseEditor(context, null);
    if (id != null && mounted) await openExercise(context, id);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<ExerciseList>(
      load: core.exercises,
      builder: (context, x) => _TrainingFrame(
        Training.exercises,
        children: [
          _PlusHead(l.myExercises, l.newExercise, _new),
          if (x.mine.isEmpty)
            Padding(
              padding: const EdgeInsets.only(bottom: 6),
              child: Text(l.myExercisesHelp, style: context.small),
            ),
          for (final e in _all ? x.mine : x.mine.take(_few))
            ExerciseTile(e, key: ValueKey('mine ${e.id}')),
          if (x.mine.length > _few && !_all)
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton(
                style: TextButton.styleFrom(padding: EdgeInsets.zero),
                onPressed: () => setState(() => _all = true),
                child: Text(l.showAllN('${x.mine.length}')),
              ),
            ),
          Heading(l.allExercises),
          for (final g in x.groups)
            Fold(
              key: ValueKey('group ${g.key}'),
              title: g.name,
              trailing: '${g.rows.length}',
              size: FoldSize.large,
              open: _open.contains(g.key),
              onToggle: (on) =>
                  setState(() => on ? _open.add(g.key) : _open.remove(g.key)),
              child: Column(
                children: [
                  for (final e in g.rows) ExerciseTile(e, key: ValueKey(e.id)),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

/// What a search found, each kind by itself.
class _Results extends StatelessWidget {
  const _Results(this.query);
  final TrainingQuery query;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final f = query.found;
    if (f == null) return const SizedBox(height: 200);
    final only = query.only;
    final none =
        (only == Training.exercises || f.workouts.isEmpty) &&
        (only == Training.workouts || f.exercises.isEmpty);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (none) Empty(icon: Ic.search, title: l.nothingFound(query.q)),
        if (only != Training.exercises && f.workouts.isNotEmpty) ...[
          Heading(l.workoutsTab, top: 14),
          for (final w in f.workouts) WorkoutTile(w),
        ],
        if (only != Training.workouts && f.exercises.isNotEmpty) ...[
          Heading(l.exercisesTab, top: 14),
          for (final e in f.exercises) ExerciseTile(e),
        ],
        Hit(
          accent: true,
          last: true,
          icon: Ic.plus,
          title: l.makeNamed(query.q),
          onTap: () async {
            final id = await openExerciseEditor(context, null, name: query.q);
            if (id != null && context.mounted) await openExercise(context, id);
          },
        ),
      ],
    );
  }
}

/// How long to rest, by how many reps.
Future<void> openRests(BuildContext context) => showAppSheet<void>(
  context,
  (context) => Loader<List<RestView>>(
    load: core.restTable,
    builder: (context, rows) {
      final l = context.l10n;
      Future<void> set(int i, int seconds) => change(
        context,
        () => core.setRests(
          seconds: [
            for (final (j, r) in rows.indexed) j == i ? seconds : r.seconds,
          ],
        ),
      );
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(l.restByRepsHelp, style: context.small),
          const SizedBox(height: 10),
          for (final (i, r) in rows.indexed)
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 6),
              child: Row(
                children: [
                  Expanded(child: Text(l.repsN(r.range))),
                  Counter(
                    value: mmss(r.seconds),
                    label: '',
                    onLess: r.seconds >= 15
                        ? () => set(i, r.seconds - 15)
                        : null,
                    onMore: () => set(i, r.seconds + 15),
                  ),
                ],
              ),
            ),
        ],
      );
    },
  ),
  title: context.l10n.restByReps,
  width: 420,
);
