import 'package:material_ui/material_ui.dart';

import '../rust/third_party/frisk_core/app/view.dart';
import '../ui/widgets.dart';

/// The method while it is written, as the recipe's page will show it. What points at
/// nothing is marked.
class MethodPreview extends StatelessWidget {
  const MethodPreview(this.method, {super.key});
  final List<MethodSection> method;

  @override
  Widget build(BuildContext context) => Panel(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 14,
      children: [
        if (method.isEmpty) Text(context.l10n.noStepsYet, style: context.muted),
        for (final s in method) ...[
          if (s.name != null) Kicker(s.name!),
          for (final step in s.steps)
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 12,
              children: [
                if (step.number != null)
                  CircleAvatar(
                    radius: 14,
                    backgroundColor: context.colors.primary,
                    child: Text(
                      '${step.number}',
                      style: context.text.labelMedium!.copyWith(
                        color: context.colors.onPrimary,
                      ),
                    ),
                  ),
                Expanded(
                  child: Text.rich(
                    TextSpan(
                      style: step.number == null ? context.muted : null,
                      children: [
                        for (final p in step.parts)
                          TextSpan(
                            text: p.text,
                            semanticsLabel: p.unknown
                                ? '${p.text}: ${context.l10n.unknownRef}'
                                : null,
                            style: !p.reference
                                ? null
                                : TextStyle(
                                    fontWeight: FontWeight.w700,
                                    color: p.unknown
                                        ? context.frisk.danger
                                        : context.colors.primary,
                                  ),
                          ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
        ],
      ],
    ),
  );
}
