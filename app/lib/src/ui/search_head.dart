import 'dart:math' as math;
import 'dart:ui' show lerpDouble;

import 'package:material_ui/material_ui.dart';

import 'widgets.dart';

/// The top of a section with a search (Mat, Träning) on a phone. The title scrolls away; the
/// search moves up beside the menu button and stays there with the parts under it.
class SearchHead extends SliverPersistentHeaderDelegate {
  SearchHead({
    required this.safe,
    required this.title,
    required this.more,
    required this.moreLabel,
    required this.search,
    this.filter,
    required this.tabs,
  });
  final double safe;
  final String title, moreLabel;
  final List<Cmd> more;
  final Widget search, tabs;
  final Widget? filter;

  static const _row = 48.0, _tabs = 40.0, _title = 46.0;

  /// How much of the top of a phone it covers while scrolling.
  static double pinned(BuildContext context) =>
      rowTop(MediaQuery.viewPaddingOf(context).top) + 104;

  /// Where the menu button is, and the search when it has moved up.
  static double rowTop(double safe) => math.max(10, safe);

  @override
  double get minExtent => rowTop(safe) + _row + 8 + _tabs + 8;
  @override
  double get maxExtent => safe + 70 + _title + 6 + _row + 8 + _tabs + 18;

  @override
  Widget build(BuildContext context, double shrink, bool overlaps) {
    final up = shrink.clamp(0.0, maxExtent - minExtent);
    final low = safe + 70 + _title + 6, high = rowTop(safe);
    final top = math.max(high, low - up);
    // has made room for the menu button before it comes beside it
    final beside = ((high + _row + 44 - top) / 40).clamp(0.0, 1.0);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: Theme.of(context).scaffoldBackgroundColor,
        border: Border(
          bottom: BorderSide(
            color: context.frisk.line.withValues(alpha: top == high ? 1 : 0),
          ),
        ),
      ),
      child: Stack(
        children: [
          Positioned(
            top: safe + 70 - up,
            left: 16,
            right: 6,
            height: _title,
            child: Opacity(
              opacity: (1 - up / 24).clamp(0.0, 1.0),
              child: IgnorePointer(
                ignoring: up > 12,
                child: Row(
                  children: [
                    Expanded(
                      child: FittedBox(
                        fit: BoxFit.scaleDown,
                        alignment: Alignment.centerLeft,
                        child: PageTitle(title),
                      ),
                    ),
                    Builder(
                      builder: (button) => IconButton(
                        icon: const Icon(Ic.more),
                        tooltip: moreLabel,
                        onPressed: () => openCmds(button, more),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          Positioned(
            top: top,
            left: lerpDouble(16, 68, beside),
            right: 16,
            height: _row,
            child: Row(
              spacing: 8,
              children: [
                Expanded(child: search),
                ?filter,
              ],
            ),
          ),
          Positioned(
            top: top + _row + 8,
            left: 16,
            right: 8,
            height: _tabs,
            child: Align(alignment: Alignment.centerLeft, child: tabs),
          ),
        ],
      ),
    );
  }

  @override
  bool shouldRebuild(SearchHead old) => true;
}
