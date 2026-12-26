import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' show readNumber;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'trainer.dart';

/// "+20" on top of one's own body, "60" otherwise.
String weightText(double kg, {required bool body}) => switch (kg) {
  _ when kg < 0 => '−${numText(-kg)}',
  _ when body && kg > 0 => '+${numText(kg)}',
  _ => numText(kg),
};

/// First on a line.
String capital(String s) => s[0].toUpperCase() + s.substring(1);

/// The next weight up or down: a plate more on a bar, a kilo when it is light.
double stepWeight(double kg, int dir) {
  final step = (dir > 0 ? kg >= 20 : kg > 20) ? 2.5 : 1.0;
  return ((kg + dir * step) * 100).round() / 100;
}

/// Changes a set of the workout going on. `again`: it is done, and can be done once more;
/// `weight`: that is what one wants to say.
Future<void> openSet(
  BuildContext context,
  TrainSet s,
  String title, {
  bool again = false,
  bool weight = false,
}) => showAppSheet<void>(
  context,
  (context) => SetForm(
    count: s.count,
    body: s.body,
    sides: s.sides,
    values: SetValues(
      reps: s.reps,
      seconds: s.seconds,
      meters: s.meters,
      weight: s.weight,
      warm: s.warm,
    ),
    weightFirst: weight,
    onSave: (v) => Trainer.instance.act(
      context,
      (t) => core.trainSet(index: s.index, values: v, now: t),
    ),
    other: !again
        ? null
        : OutlinedButton(
            onPressed: () async {
              final navigator = Navigator.of(context);
              if (await Trainer.instance.act(
                context,
                (t) => core.trainJump(index: s.index, now: t),
              )) {
                navigator.pop();
              }
            },
            child: Text(context.l10n.doAgain),
          ),
  ),
  title: '$title, ${context.l10n.setN('${s.nr}').toLowerCase()}',
  width: 420,
);

/// How many (or how long, or how far) and how heavy a set was.
class SetForm extends StatefulWidget {
  const SetForm({
    super.key,
    required this.count,
    required this.body,
    required this.sides,
    required this.values,
    required this.onSave,
    this.onRemove,
    this.other,
    this.weightFirst = false,
  });
  final String count;
  final bool body, sides, weightFirst;
  final SetValues values;

  /// Whether it went well.
  final Future<bool> Function(SetValues) onSave;
  final VoidCallback? onRemove;
  final Widget? other;

  @override
  State<SetForm> createState() => _SetFormState();
}

class _SetFormState extends State<SetForm> {
  late final _reps = TextEditingController(text: numText(widget.values.reps));
  late final _km = TextEditingController(
    text: widget.values.meters == null
        ? ''
        : numText(widget.values.meters! / 1000),
  );
  late final _seconds = TextEditingController(
    text: widget.values.seconds == null ? '' : mmss(widget.values.seconds!),
  );
  late final _weight = TextEditingController(
    text: numText(widget.values.weight),
  );
  late bool _warm = widget.values.warm;

  @override
  void dispose() {
    for (final c in [_reps, _km, _seconds, _weight]) {
      c.dispose();
    }
    super.dispose();
  }

  double? _n(TextEditingController c) => readNumber(text: c.text);

  /// "1:30" or "90".
  double? _time() {
    final parts = _seconds.text.trim().split(':');
    var s = 0.0;
    for (final p in parts) {
      final n = readNumber(text: p);
      if (n == null) return null;
      s = s * 60 + n;
    }
    return s;
  }

  void _step(TextEditingController c, double by) => setState(() {
    final v = (_n(c) ?? 0) + by;
    c.text = numText(v < 0 ? 0 : (v * 100).round() / 100);
  });

  Future<void> _save() async {
    final km = _n(_km);
    final weight = _n(_weight);
    final ok = await widget.onSave(
      SetValues(
        reps: widget.count == 'reps' ? _n(_reps) : widget.values.reps,
        seconds: widget.count == 'reps' ? widget.values.seconds : _time(),
        meters: widget.count == 'distance'
            ? (km == null ? null : (km * 1000).roundToDouble())
            : widget.values.meters,
        weight: weight == 0 ? null : weight,
        warm: _warm,
      ),
    );
    if (ok && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final weight = AmountRow(
      controller: _weight,
      label: widget.body ? l.extraWeight : l.weightKg,
      units: const [(null, 'kg')],
      clearable: true,
      onChanged: () {},
      onStep: (d) => setState(() {
        final now = _n(_weight) ?? 0;
        final next = stepWeight(now, d);
        // less than nothing is help from a band, which only one's own body can have
        _weight.text = numText(next < 0 && !widget.body ? 0 : next);
      }),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (widget.weightFirst) ...[weight, const SizedBox(height: 16)],
        switch (widget.count) {
          'reps' => AmountRow(
            controller: _reps,
            label: capital(widget.sides ? l.repsPerSide : l.reps),
            onChanged: () {},
            onStep: (d) => _step(_reps, d.toDouble()),
          ),
          'distance' => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: 16,
            children: [
              AmountRow(
                controller: _km,
                label: l.howFar,
                units: const [(null, 'km')],
                onChanged: () {},
                onStep: (d) => _step(_km, d * 0.1),
              ),
              TextBox(
                controller: _seconds,
                label: l.timeMinSec,
                hint: '10:00',
                keyboard: TextInputType.datetime,
              ),
            ],
          ),
          _ => TextBox(
            controller: _seconds,
            label: l.timeMinSec,
            hint: '0:30',
            keyboard: TextInputType.datetime,
          ),
        },
        if (!widget.weightFirst) ...[const SizedBox(height: 16), weight],
        const SizedBox(height: 8),
        CheckRow(
          l.warmUpSet,
          on: _warm,
          onChanged: (on) => setState(() => _warm = on),
        ),
        SheetActions(
          main: FilledButton(onPressed: _save, child: Text(l.save)),
          other: widget.other,
          onRemove: widget.onRemove,
        ),
      ],
    );
  }
}

/// A number in a box, and what it is.
class Figure extends StatelessWidget {
  const Figure(this.value, this.name, {super.key});
  final String value, name;

  @override
  Widget build(BuildContext context) => MergeSemantics(
    child: Container(
      padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 13),
      decoration: BoxDecoration(
        color: context.frisk.soft,
        borderRadius: radius,
      ),
      child: Column(
        children: [
          FittedBox(
            fit: BoxFit.scaleDown,
            child: Text(
              value,
              style: context.even(
                context.text.titleLarge!.copyWith(fontSize: 23),
              ),
            ),
          ),
          Text(name, style: context.small, textAlign: TextAlign.center),
        ],
      ),
    ),
  );
}

/// How hard it was.
String effortName(L10n l, String key) => switch (key) {
  'easy' => l.effortEasy,
  'hard' => l.effortHard,
  _ => l.effortOk,
};

class EffortPick extends StatelessWidget {
  const EffortPick(this.value, this.onChanged, {super.key});
  final String value;
  final ValueChanged<String> onChanged;

  @override
  Widget build(BuildContext context) => Chips(
    children: [
      for (final e in ['easy', 'ok', 'hard'])
        Pick(
          effortName(context.l10n, e),
          on: value == e,
          onTap: () => onChanged(e),
        ),
    ],
  );
}
