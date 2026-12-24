import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import 'widgets.dart';

/// A mouse drags at once; a finger scrolls, unless it is held still first.
bool get hasMouse => switch (defaultTargetPlatform) {
  TargetPlatform.linux ||
  TargetPlatform.macOS ||
  TargetPlatform.windows => true,
  _ => false,
};

/// Something in a list that can be dragged to another place in it, or in another list
/// of the same things. The page scrolls along at its edges.
class Movable<T extends Object> extends StatefulWidget {
  const Movable({
    super.key,
    required this.data,
    required this.label,
    required this.onDrop,
    required this.child,
    this.accepts,
  });
  final T data;

  /// What follows the finger.
  final String label;

  /// Something else was dropped on this one: over it or under it.
  final void Function(T dropped, {required bool above}) onDrop;
  final bool Function(T)? accepts;
  final Widget child;

  @override
  State<Movable<T>> createState() => _MovableState<T>();
}

class _MovableState<T extends Object> extends State<Movable<T>>
    with AutomaticKeepAliveClientMixin {
  /// Something is held over this one: above its middle or below.
  bool? _above;
  bool _dragging = false;
  EdgeDraggingAutoScroller? _scroller;

  // the page may scroll far from where the drag began
  @override
  bool get wantKeepAlive => _dragging;

  bool _isAbove(Offset at) {
    final box = context.findRenderObject()! as RenderBox;
    return box.globalToLocal(at).dy < box.size.height / 2;
  }

  void _drag(bool on) {
    _dragging = on;
    updateKeepAlive();
    if (on) {
      _scroller = EdgeDraggingAutoScroller(
        Scrollable.of(context),
        velocityScalar: 30,
      );
    } else {
      _scroller?.stopAutoScroll();
    }
  }

  void _moved(DragUpdateDetails u) => _scroller?.startAutoScrollIfNecessary(
    Rect.fromCenter(center: u.globalPosition, width: 1, height: 140),
  );

  @override
  Widget build(BuildContext context) {
    super.build(context);
    // its own material: a ripple would end up under the colour behind it
    final row = Material(type: MaterialType.transparency, child: widget.child);
    final held = Transform.translate(
      offset: const Offset(-28, -28),
      child: Material(
        elevation: 6,
        borderRadius: radius,
        color: context.frisk.surface,
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 260),
            child: Text(widget.label, style: context.text.titleSmall),
          ),
        ),
      ),
    );
    final left = Opacity(opacity: 0.35, child: row);
    BorderSide line(bool on) => BorderSide(
      color: on ? context.colors.primary : Colors.transparent,
      width: 2.5,
    );
    return DragTarget<T>(
      onWillAcceptWithDetails: (x) =>
          x.data != widget.data && (widget.accepts?.call(x.data) ?? true),
      onMove: (x) {
        final above = _isAbove(x.offset);
        if (above != _above) setState(() => _above = above);
      },
      onLeave: (_) => setState(() => _above = null),
      onAcceptWithDetails: (x) {
        final above = _isAbove(x.offset);
        setState(() => _above = null);
        widget.onDrop(x.data, above: above);
      },
      builder: (context, _, _) => DecoratedBox(
        position: DecorationPosition.foreground,
        decoration: BoxDecoration(
          border: Border(
            top: line(_above == true),
            bottom: line(_above == false),
          ),
        ),
        child: hasMouse
            ? Draggable<T>(
                data: widget.data,
                dragAnchorStrategy: pointerDragAnchorStrategy,
                feedback: held,
                childWhenDragging: left,
                onDragStarted: () => _drag(true),
                onDragUpdate: _moved,
                onDragEnd: (_) => _drag(false),
                child: row,
              )
            : LongPressDraggable<T>(
                data: widget.data,
                delay: const Duration(milliseconds: 350),
                dragAnchorStrategy: pointerDragAnchorStrategy,
                feedback: held,
                childWhenDragging: left,
                onDragStarted: () => _drag(true),
                onDragUpdate: _moved,
                onDragEnd: (_) => _drag(false),
                child: row,
              ),
      ),
    );
  }
}
