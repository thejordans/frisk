import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' show readNumber;
import '../rust/api/training.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'trainer.dart';

/// First on a line.
String capital(String s) => s[0].toUpperCase() + s.substring(1);

/// The next weight up or down: a plate more on a bar, a kilo when it is light.
double stepWeight(double kg, int dir) {
  final step = (dir > 0 ? kg >= 20 : kg > 20) ? 2.5 : 1.0;
  return ((kg + dir * step) * 100).round() / 100;
}

/// The same in a field; with nothing left there is no weight.
void stepWeightField(TextEditingController c, int dir) {
  final kg = stepWeight(readNumber(text: c.text) ?? 0, dir);
  c.text = kg <= 0 ? '' : numText(kg);
}

/// Changes a set that is done of the workout going on, or does it again.
Future<void> openSet(BuildContext context, TrainSet s, String title) =>
    showAppSheet<void>(
      context,
      (context) => SetForm(
        count: s.count,
        sides: s.sides,
        values: SetValues(
          reps: s.reps,
          seconds: s.seconds,
          meters: s.meters,
          weight: s.weight,
          warm: s.warm,
        ),
        onSave: (v) => Trainer.instance.act(
          context,
          (t) => core.trainSet(index: s.index, values: v, now: t),
        ),
        other: OutlinedButton(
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
    required this.sides,
    required this.values,
    required this.onSave,
    this.onRemove,
    this.other,
  });
  final String count;
  final bool sides;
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

  /// Short ones are said in metres.
  late String _unit = (widget.values.meters ?? 1000) < 1000 ? 'm' : 'km';
  late final _far = TextEditingController(
    text: switch (widget.values.meters) {
      null => '',
      final m => numText(core.changeDistance(value: m, from: 'm', to: _unit)),
    },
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
    for (final c in [_reps, _far, _seconds, _weight]) {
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
    final far = _n(_far);
    final weight = _n(_weight);
    final ok = await widget.onSave(
      SetValues(
        reps: widget.count == 'reps' ? _n(_reps) : widget.values.reps,
        seconds: widget.count == 'reps' ? widget.values.seconds : _time(),
        meters: widget.count == 'distance'
            ? (far == null
                  ? null
                  : core.changeDistance(value: far, from: _unit, to: 'm'))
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
      label: l.weight,
      units: const [(null, 'kg')],
      clearable: true,
      onChanged: () {},
      onStep: (d) => setState(() => stepWeightField(_weight, d)),
    );
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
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
              DistanceRow(
                controller: _far,
                unit: _unit,
                onUnit: (u) => setState(() => _unit = u),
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
        const SizedBox(height: 16),
        weight,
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

/// How far: a number and what it is in.
class DistanceRow extends StatelessWidget {
  const DistanceRow({
    super.key,
    required this.controller,
    required this.unit,
    required this.onUnit,
  });
  final TextEditingController controller;
  final String unit;
  final ValueChanged<String> onUnit;

  double? get _now => readNumber(text: controller.text);

  void _step(int dir) {
    final v = _now ?? 0;
    final by = switch (unit) {
      'm' => (dir > 0 ? v < 200 : v <= 200) ? 10.0 : 100.0,
      'mil' => 0.1,
      _ => 0.5,
    };
    final next = ((v + dir * by) * 100).round() / 100;
    controller.text = next <= 0 ? '' : numText(next);
  }

  @override
  Widget build(BuildContext context) => AmountRow(
    controller: controller,
    label: context.l10n.howFar,
    unit: unit,
    units: [for (final u in core.distanceUnits()) (u.key, u.name)],
    clearable: true,
    onChanged: () {},
    onStep: _step,
    onUnit: (u) {
      final v = _now;
      if (v != null) {
        controller.text = numText(
          core.changeDistance(value: v, from: unit, to: u!),
        );
      }
      onUnit(u!);
    },
  );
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
