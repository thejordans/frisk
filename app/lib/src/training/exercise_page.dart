import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';
import 'package:url_launcher/url_launcher.dart';

import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/trend_chart.dart';
import '../ui/widgets.dart';
import 'exercise_editor.dart';
import 'muscles.dart';
import 'row_sheet.dart';
import 'session_page.dart';
import 'set_form.dart' show capital;
import 'start_sheet.dart';
import 'trainer.dart';
import 'workout_page.dart';

Future<void> openExercise(BuildContext context, String id) =>
    pushPage(context, (_) => ExercisePage(id: id));

/// "5 dagar sedan", "igår".
String agoText(L10n l, String? day) {
  if (day == null) return '';
  final n = dayOf(today()).difference(dayOf(day)).inDays;
  return switch (n) {
    <= 0 => l.today.toLowerCase(),
    1 => l.yesterday.toLowerCase(),
    < 14 => l.daysAgo(n),
    < 60 => l.weeksAgo(n ~/ 7),
    _ => l.monthsAgo(n ~/ 30),
  };
}

/// The muscles an exercise trains, for the drawing.
Map<String, double> musclesOf(ExerciseView e) => {
  for (final m in e.also) m.key: 0.25,
  for (final m in e.main) m.key: 1,
};

/// An exercise: how it is done, what it trains, and how it has gone.
class ExercisePage extends StatefulWidget {
  const ExercisePage({super.key, required this.id});
  final String id;

  @override
  State<ExercisePage> createState() => _ExercisePageState();
}

class _ExercisePageState extends State<ExercisePage> {
  String get id => widget.id;

  /// How many times show, until all are asked for.
  static const _few = 5;
  bool _all = false;

  /// What it was counted in, for one that has been done in more ways than one.
  String? _way;

  /// "Starta": how it is to be done, and then it alone.
  Future<void> _start() async {
    RowDraft? row;
    await change(
      context,
      () async => row = await core.newRow(exercise: id, sets: 3, mode: 'sets'),
    );
    if (row == null || !mounted) return;
    final how = await openRow(context, row: row, use: RowUse.start);
    if (how != null && mounted) await startExercise(context, how);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    return Loader<ExerciseView>(
      load: () => core.exercise(id: id),
      builder: (context, e) => ListenableBuilder(
        listenable: Trainer.instance,
        builder: (context, _) => _page(context, l, e),
      ),
    );
  }

  Widget _page(BuildContext context, L10n l, ExerciseView e) {
    final way =
        e.ways.where((w) => w.count == _way).firstOrNull ?? e.ways.firstOrNull;
    return AppPage(
      part: Part.training,
      training: Training.exercises,
      maxWidth: 720,
      back: l.exercisesTab,
      tools: [
        PageTool(Ic.edit, l.edit, () => openExerciseEditor(context, id)),
        PageTool.more(l.moreToDo, [
          if (e.changed)
            Cmd(
              Ic.undo,
              l.resetExercise,
              () => takeAway(
                context,
                'exercise_changes',
                id,
                l.exerciseReset(e.name),
              ),
            ),
          Cmd(
            Ic.trash,
            l.removeExercise,
            () => takeAway(
              context,
              'exercise',
              id,
              l.exerciseRemoved(e.name),
              leave: true,
            ),
            danger: true,
          ),
        ]),
      ],
      // with one going on the bar leads to it
      action: Trainer.instance.now != null
          ? null
          : PageAction(l.start, _start, icon: Ic.play),
      head: [
        if (e.photos.isNotEmpty) ...[
          _Photos(e.photos),
          const SizedBox(height: 14),
        ],
        if (e.groups.isNotEmpty) ...[
          Wrap(
            spacing: 6,
            runSpacing: 6,
            children: [for (final g in e.groups) Tag(g)],
          ),
          const SizedBox(height: 8),
        ],
        PageTitle(e.name),
        if (e.variants.isNotEmpty)
          Padding(
            padding: const EdgeInsets.only(top: 4),
            child: Text(
              '${l.variants}: ${e.variants.join(', ')}',
              style: context.muted,
            ),
          ),
      ],
      children: [
        if (e.how.isNotEmpty || e.link != null) ...[
          Heading(l.howTo),
          HowSteps(e),
        ],
        if (e.main.isNotEmpty) ...[
          Heading(l.muscles),
          Text(
            [
              e.main.map((m) => m.name).join(', '),
              if (e.also.isNotEmpty)
                l.alsoMuscles(
                  e.also.map((m) => m.name.toLowerCase()).join(', '),
                ),
            ].join('. '),
          ),
          const SizedBox(height: 12),
          MuscleFigure(musclesOf(e)),
        ],
        Heading(l.howItWent),
        if (e.times.isEmpty)
          Text(l.notDoneYet, style: context.small)
        else ...[
          if (way != null) ...[
            if (e.ways.length > 1)
              Align(
                alignment: Alignment.centerLeft,
                child: Padding(
                  padding: const EdgeInsets.only(bottom: 6),
                  child: Segmented<String>(
                    value: way.count,
                    options: [
                      for (final w in e.ways) (w.count, countName(l, w.count)),
                    ],
                    onChanged: (c) => setState(() => _way = c),
                  ),
                ),
              ),
            if (way.best.isNotEmpty)
              Hit(
                icon: Ic.star,
                title: l.best,
                detail: way.bestDay == null ? '' : longDay(l, way.bestDay!),
                value: way.best,
                onTap: null,
              ),
            if (way.curve.length > 1) _Curve(way, key: ValueKey(way.count)),
          ],
          for (final t in _all ? e.times : e.times.take(_few))
            Hit(
              title: t.text,
              detail: [longDay(l, t.day), ?t.variant].join(' · '),
              goes: true,
              onTap: () => openSession(context, t.session),
            ),
          if (e.times.length > _few && !_all)
            Align(
              alignment: Alignment.centerLeft,
              child: TextButton(
                style: TextButton.styleFrom(padding: EdgeInsets.zero),
                onPressed: () => setState(() => _all = true),
                child: Text(l.showAllN('${e.times.length}')),
              ),
            ),
        ],
        if (e.workouts.isNotEmpty) ...[
          Heading(l.inWorkouts),
          for (final w in e.workouts)
            Hit(
              title: w.title,
              goes: true,
              onTap: () => openWorkout(context, w.id),
            ),
        ],
      ],
    );
  }
}

/// The best of each time, over the times.
class _Curve extends StatelessWidget {
  const _Curve(this.w, {super.key});
  final ExerciseWay w;

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final (unit, String Function(double) say) = switch (w.curveOf) {
      'weight' => ('kg', n1),
      'time' => ('s', n0),
      'distance' => ('m', n0),
      _ => ('reps', n0),
    };
    final values = [for (final p in w.curve) p.value];
    return Padding(
      padding: const EdgeInsets.only(top: 6, bottom: 6),
      child: TrendChart(
        id: 'exercise',
        name: l.bestEachTime,
        days: [for (final p in w.curve) p.day],
        series: [ChartSeries(l.bestEachTime, values)],
        averages: [
          ChartAverage(l.firstTime, values.first),
          ChartAverage(l.latestTime, values.last),
          ChartAverage(l.trHighest, values.reduce(math.max)),
        ],
        kind: ChartKind.line,
        fitted: true,
        format: (v) => '${say(v)} $unit',
        dayLabel: shortDay,
        height: 150,
      ),
    );
  }
}

/// What is counted, in words.
String countName(L10n l, String count) => capital(switch (count) {
  'time' => l.timeWord,
  'distance' => l.distance,
  _ => l.reps,
});

class _Photos extends StatelessWidget {
  const _Photos(this.photos);
  final List<PhotoView> photos;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      Widget one(PhotoView p, double w) => ClipRRect(
        borderRadius: radius,
        child: SizedBox(
          width: w,
          height: w * 0.66,
          child: Photo(p, pixels: 1200),
        ),
      );
      if (photos.length == 1) {
        final w = box.maxWidth.clamp(0.0, 520.0);
        return Align(
          alignment: Alignment.centerLeft,
          child: one(photos.first, w),
        );
      }
      final w = (box.maxWidth * 0.78).clamp(0.0, 380.0);
      return SizedBox(
        height: w * 0.66,
        child: ListView.separated(
          scrollDirection: Axis.horizontal,
          itemCount: photos.length,
          separatorBuilder: (_, _) => const SizedBox(width: 10),
          itemBuilder: (_, i) => one(photos[i], w),
        ),
      );
    },
  );
}

/// How an exercise is done, step by step, and the link that goes with it.
class HowSteps extends StatelessWidget {
  const HowSteps(this.e, {super.key});
  final ExerciseView e;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final (i, s) in e.how.indexed)
        Padding(
          padding: const EdgeInsets.symmetric(vertical: 4),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (e.how.length > 1)
                SizedBox(
                  width: 24,
                  child: Text(
                    '${i + 1}.',
                    style: context.text.bodyMedium!.copyWith(
                      fontWeight: FontWeight.w700,
                      color: context.colors.primary,
                    ),
                  ),
                ),
              Expanded(child: Text(s)),
            ],
          ),
        ),
      if (e.link case final link?)
        Align(
          alignment: Alignment.centerLeft,
          child: TextButton.icon(
            style: TextButton.styleFrom(padding: EdgeInsets.zero),
            onPressed: () => launchUrl(
              Uri.parse(link),
              mode: LaunchMode.externalApplication,
            ),
            icon: const Icon(Ic.open),
            label: Text(context.l10n.openLink),
          ),
        ),
    ],
  );
}

/// The small i at an exercise: how it is done, while one does it.
class HowInfo extends StatelessWidget {
  const HowInfo(this.id, {super.key});
  final String id;

  @override
  Widget build(BuildContext context) => IconButton(
    icon: const Icon(Ic.info),
    color: context.frisk.muted,
    tooltip: context.l10n.howTo,
    onPressed: () async {
      final ExerciseView e;
      try {
        e = await core.exercise(id: id);
      } catch (_) {
        return;
      }
      if (!context.mounted) return;
      await showAppSheet<void>(
        context,
        (context) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 14,
          children: [
            if (e.photos.isNotEmpty) _Photos(e.photos),
            if (e.how.isEmpty && e.link == null && e.photos.isEmpty)
              Text(context.l10n.noHow),
            HowSteps(e),
            if (e.main.isNotEmpty) MuscleFigure(musclesOf(e), height: 180),
          ],
        ),
        title: e.name,
        width: 460,
      );
    },
  );
}
