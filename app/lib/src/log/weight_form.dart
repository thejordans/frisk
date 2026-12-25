import 'package:material_ui/material_ui.dart';

import '../rust/api/app.dart' as core;
import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// The weight on a day, in a window: a new one, or another for the one there is.
class WeightForm extends StatelessWidget {
  const WeightForm(this.day, {super.key});
  final String day;

  @override
  Widget build(BuildContext context) => Loader<DayView>(
    load: () => core.dayView(day: day),
    builder: (_, d) => _Form(d),
  );
}

class _Form extends StatefulWidget {
  const _Form(this.d);
  final DayView d;

  @override
  State<_Form> createState() => _FormState();
}

class _FormState extends State<_Form> {
  late final bool _own = widget.d.weight?.day == widget.d.day;
  late final _kg = TextEditingController(
    text: _own ? numText(widget.d.weight!.kg) : '',
  );

  @override
  void dispose() {
    _kg.dispose();
    super.dispose();
  }

  Future<void> _save(double kg) async {
    final ok = await change(
      context,
      () => core.setWeight(day: widget.d.day, kg: kg),
    );
    if (ok && mounted) Navigator.pop(context);
  }

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final last = widget.d.weight;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        if (last != null && !_own) ...[
          Text(
            l.weightLast(numText(last.kg), shortDay(last.day)),
            style: context.small,
          ),
          const SizedBox(height: 14),
        ],
        NumberField(
          controller: _kg,
          label: l.kilo,
          autofocus: true,
          hint: last == null ? null : numText(last.kg),
        ),
        ValueListenableBuilder(
          valueListenable: _kg,
          builder: (context, v, _) {
            final kg = core.readNumber(text: v.text);
            return SheetActions(
              main: FilledButton(
                onPressed: kg == null ? null : () => _save(kg),
                child: Text(l.save),
              ),
              onRemove: !_own
                  ? null
                  : () => takeAway(
                      context,
                      'weight',
                      widget.d.day,
                      l.weightRemoved,
                      leave: true,
                    ),
            );
          },
        ),
      ],
    );
  }
}
