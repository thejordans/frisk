import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';
import 'body_figure.dart';

/// The weight, a measurement or something worked out from them.
String measureName(L10n l, String key) => switch (key) {
  'weight' => l.weight,
  'waist' => l.mWaist,
  'hips' => l.mHips,
  'neck' => l.mNeck,
  'chest' => l.mChest,
  'arm' => l.mArm,
  'thigh' => l.mThigh,
  'calf' => l.mCalf,
  'fat' => l.mFat,
  'waist_height' => l.wWaistHeight,
  'body_fat' => l.wBodyFat,
  _ => l.wVisceral,
};

/// Changing what was measured on a day.
Future<void> openBody(BuildContext context, String day) => showAppSheet<void>(
  context,
  (_) => BodyFields(day),
  title: context.l10n.bodyOn(longDay(context.l10n, day).toLowerCase()),
  width: 440,
);

/// Which measurements to follow: only they are asked for and shown.
Future<void> chooseMeasures(BuildContext context) => showAppSheet<void>(
  context,
  (context) => Loader<ProfileView>(
    load: () => core.profile(day: today()),
    builder: (context, p) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(context.l10n.chooseMeasuresHelp, style: context.small),
        const SizedBox(height: 8),
        for (final k in core.allMeasures())
          CheckRow(
            measureName(context.l10n, k),
            on: p.measures.contains(k),
            onChanged: (on) => change(
              context,
              () => core.follow(
                measures: [...p.measures.where((x) => x != k), if (on) k],
              ),
            ),
          ),
      ],
    ),
  ),
  title: context.l10n.chooseMeasures,
  width: 440,
);

/// How and where to measure, drawn.
class HowToMeasure extends StatelessWidget {
  const HowToMeasure({super.key});

  @override
  Widget build(BuildContext context) => Info(
    context.l10n.howToMeasure,
    context.l10n.howToMeasureHelp,
    more: const BodyFigure(),
  );
}

/// The weight and the measurements of a day, in a window. All of it can be left empty.
class BodyFields extends StatefulWidget {
  const BodyFields(this.day, {super.key});
  final String day;

  @override
  State<BodyFields> createState() => _BodyFieldsState();
}

class _BodyFieldsState extends State<BodyFields> {
  /// One per field, made as the fields come: another can be chosen while filling in.
  final _all = <String, TextEditingController>{};

  @override
  void dispose() {
    for (final c in _all.values) {
      c.dispose();
    }
    super.dispose();
  }

  TextEditingController _of(String key, double? value) => _all.putIfAbsent(
    key,
    () =>
        TextEditingController(text: value == null ? '' : numText(value))
          ..addListener(() => setState(() {})),
  );

  double? _n(String key) => core.readNumber(text: _all[key]?.text ?? '');

  Future<void> _save(BodyForm f) async {
    final ok = await change(
      context,
      () => core.saveBody(
        day: widget.day,
        weight: _n('weight'),
        values: [
          for (final x in f.fields) BodyValue(key: x.key, value: _n(x.key)),
        ],
      ),
    );
    if (ok && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) => Loader<BodyForm>(
    load: () => core.bodyForm(day: widget.day),
    builder: (context, f) {
      final l = context.l10n;
      final last = f.weightLast;
      final own = f.weight != null || f.fields.any((x) => x.value != null);
      // made here, and not when saving: what is typed is kept in them
      final weight = _of('weight', f.weight);
      final fields = [for (final x in f.fields) (x, _of(x.key, x.value))];
      final any = [
        'weight',
        for (final x in f.fields) x.key,
      ].any((k) => _n(k) != null);
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          NumberField(
            controller: weight,
            label: '${l.weight} (kg)',
            autofocus: true,
            hint: last == null ? null : l.lastTime(numText(last.kg)),
          ),
          const SizedBox(height: 18),
          Row(
            children: [
              Text(l.measuresTitle, style: context.text.titleSmall),
              const HowToMeasure(),
            ],
          ),
          const SizedBox(height: 4),
          if (fields.isNotEmpty)
            FieldGrid(
              minWidth: 150,
              children: [
                for (final (x, c) in fields)
                  NumberField(
                    controller: c,
                    label: '${measureName(l, x.key)} (${x.unit})',
                    hint: x.last == null
                        ? null
                        : l.lastTime(numText(x.last!.value)),
                  ),
              ],
            ),
          const SizedBox(height: 6),
          Hit(
            accent: true,
            goes: true,
            title: l.chooseMeasures,
            onTap: () => chooseMeasures(context),
          ),
          SheetActions(
            main: FilledButton(
              onPressed: any || own ? () => _save(f) : null,
              child: Text(l.save),
            ),
            onRemove: !own
                ? null
                : () => takeAway(
                    context,
                    'body',
                    widget.day,
                    l.bodyRemoved,
                    leave: true,
                  ),
          ),
        ],
      );
    },
  );
}
