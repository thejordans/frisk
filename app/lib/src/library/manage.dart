import 'package:material_ui/material_ui.dart';

import '../ui/widgets.dart';

/// A row in a library group: what it is, indented under what it belongs to.
class LibraryRow extends StatelessWidget {
  const LibraryRow({
    super.key,
    required this.name,
    required this.onTap,
    this.depth = 0,
    this.brand,
    this.count = 0,
    this.kcal,
    this.open,
    this.onFold,
  });
  final String name;
  final VoidCallback onTap;
  final int depth;
  final String? brand;

  /// How many recipes use it.
  final int count;

  /// Per 100 g of an ingredient, per portion of a dish.
  final double? kcal;

  /// With something under it: whether that shows.
  final bool? open;
  final VoidCallback? onFold;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(left: 22.0 * depth),
    child: Row(
      children: [
        SizedBox(
          width: 38,
          child: open == null
              ? null
              : IconButton(
                  icon: Icon(open! ? Ic.chevronDown : Ic.chevronRight),
                  iconSize: 17,
                  constraints: const BoxConstraints.tightFor(
                    width: 38,
                    height: 36,
                  ),
                  padding: EdgeInsets.zero,
                  style: IconButton.styleFrom(
                    tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                  ),
                  color: context.frisk.muted,
                  tooltip: context.l10n.unfold(name),
                  onPressed: onFold,
                ),
        ),
        Expanded(
          child: InkWell(
            borderRadius: BorderRadius.circular(8),
            onTap: onTap,
            child: Container(
              constraints: const BoxConstraints(minHeight: 38),
              padding: const EdgeInsets.symmetric(horizontal: 4, vertical: 6),
              child: Row(
                spacing: 10,
                children: [
                  Expanded(
                    child: Row(
                      spacing: 8,
                      children: [
                        Flexible(
                          child: Text(
                            name,
                            style: context.text.labelLarge!.copyWith(
                              fontSize: 16,
                            ),
                          ),
                        ),
                        if (brand != null) Tag(brand!, soft: true),
                        if (count > 0) CountDot(count, soft: true),
                      ],
                    ),
                  ),
                  if (kcal != null)
                    Text(
                      context.l10n.kcalValue(n0(kcal!)),
                      style: context.even(context.small),
                    ),
                ],
              ),
            ),
          ),
        ),
      ],
    ),
  );
}

/// A label and what it is, like an entry's parts: a name that opens and its amount.
class PartRow extends StatelessWidget {
  const PartRow(this.name, this.amount, {super.key, this.value, this.onTap});
  final String name, amount;
  final String? value;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => InkWell(
    onTap: onTap,
    child: Container(
      constraints: const BoxConstraints(minHeight: 42),
      padding: const EdgeInsets.symmetric(vertical: 8, horizontal: 2),
      decoration: BoxDecoration(
        border: Border(bottom: BorderSide(color: context.frisk.line)),
      ),
      child: Row(
        spacing: 12,
        children: [
          Expanded(
            child: Text(
              name,
              style: onTap == null
                  ? null
                  : TextStyle(
                      decoration: TextDecoration.underline,
                      decorationColor: context.frisk.muted,
                    ),
            ),
          ),
          Text(amount, style: context.muted),
          if (value != null) Text(value!, style: context.small),
        ],
      ),
    ),
  );
}
