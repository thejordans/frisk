import 'package:material_ui/material_ui.dart';

import 'widgets.dart';

/// One thing to do, in a small menu.
class Cmd {
  const Cmd(
    this.icon,
    this.label,
    this.onTap, {
    this.danger = false,
    this.on = false,
  });
  final IconData icon;
  final String label;
  final VoidCallback onTap;

  /// Takes something away: red, and last.
  final bool danger;

  /// The one there is now, of ways to show a thing: ticked.
  final bool on;
}

/// The small menu at a button (`button` is its context): what can be done with a thing,
/// or the ways to do one. Under the button, or over it at the bottom of the screen.
Future<void> openCmds(BuildContext button, List<Cmd> what) async {
  final box = button.findRenderObject()! as RenderBox;
  final root = Navigator.of(button, rootNavigator: true);
  final screen = root.overlay!.context.findRenderObject()! as RenderBox;
  final at = box.localToGlobal(Offset.zero, ancestor: screen) & box.size;
  final height = 48.0 * what.length + 16;
  final low = at.center.dy > screen.size.height / 2;
  final y = low ? at.top - height - 8 : at.bottom + 6;
  final i = await showMenu<int>(
    context: button,
    useRootNavigator: true,
    constraints: const BoxConstraints(minWidth: 210, maxWidth: 340),
    position: RelativeRect.fromLTRB(
      at.left,
      y,
      screen.size.width - at.right,
      screen.size.height - y,
    ),
    items: [
      for (final (i, c) in what.indexed)
        PopupMenuItem(
          value: i,
          height: 48,
          child: Builder(
            builder: (context) {
              final color = c.danger
                  ? context.frisk.danger
                  : c.on
                  ? context.colors.primary
                  : null;
              return Semantics(
                selected: c.on,
                child: Row(
                  spacing: 12,
                  children: [
                    Icon(c.icon, size: 20, color: color ?? context.frisk.muted),
                    Expanded(
                      child: Text(
                        c.label,
                        style: context.text.titleSmall!.copyWith(
                          fontWeight: FontWeight.w600,
                          color: color,
                        ),
                      ),
                    ),
                    if (c.on) Icon(Ic.check, size: 18, color: color),
                  ],
                ),
              );
            },
          ),
        ),
    ],
  );
  if (i != null) what[i].onTap();
}
