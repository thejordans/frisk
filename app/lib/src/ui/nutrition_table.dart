import 'package:material_ui/material_ui.dart';

import '../rust/third_party/frisk_core/app/view.dart';
import 'theme.dart';

/// Nutrition values in label order, what belongs to another indented under it.
class NutritionTable extends StatelessWidget {
  const NutritionTable(this.rows, {super.key});
  final List<NutrientRow> rows;

  @override
  Widget build(BuildContext context) => Column(
    children: [
      for (final r in rows)
        MergeSemantics(
          child: Container(
            padding: EdgeInsets.only(left: r.sub ? 16 : 0, top: 6, bottom: 6),
            decoration: BoxDecoration(
              border: Border(bottom: BorderSide(color: context.frisk.line)),
            ),
            child: Row(
              children: [
                Expanded(
                  child: Text(r.name, style: r.sub ? context.small : null),
                ),
                Text(r.amount, style: r.sub ? context.small : null),
              ],
            ),
          ),
        ),
    ],
  );
}
