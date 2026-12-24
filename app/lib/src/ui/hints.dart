import 'package:material_ui/material_ui.dart';

import 'widgets.dart';

/// What to choose under a field while typing in it, floating over what is below.
class HintBox extends StatefulWidget {
  const HintBox({super.key, required this.child, required this.hints});
  final Widget child;

  /// None: nothing is shown.
  final List<Hint> hints;

  @override
  State<HintBox> createState() => _HintBoxState();
}

class Hint {
  const Hint(this.title, this.onTap, {this.badge, this.detail = '', this.icon});
  final String title;
  final VoidCallback? onTap;

  /// What it is, in a small pill.
  final String? badge;
  final String detail;

  /// Something to do and not something found.
  final IconData? icon;
}

class _HintBoxState extends State<HintBox> {
  final _link = LayerLink();
  final _portal = OverlayPortalController();
  bool _focused = false;

  bool get _open => _focused && widget.hints.isNotEmpty;

  void _sync() => WidgetsBinding.instance.addPostFrameCallback((_) {
    if (!mounted || _open == _portal.isShowing) return;
    _open ? _portal.show() : _portal.hide();
  });

  @override
  Widget build(BuildContext context) {
    _sync();
    return Focus(
      skipTraversal: true,
      canRequestFocus: false,
      onFocusChange: (on) => setState(() => _focused = on),
      child: LayoutBuilder(
        builder: (context, box) => CompositedTransformTarget(
          link: _link,
          child: OverlayPortal(
            controller: _portal,
            overlayChildBuilder: (_) => Positioned(
              width: box.maxWidth,
              child: CompositedTransformFollower(
                link: _link,
                showWhenUnlinked: false,
                targetAnchor: Alignment.bottomLeft,
                offset: const Offset(0, 6),
                child: TextFieldTapRegion(child: _list(context)),
              ),
            ),
            child: widget.child,
          ),
        ),
      ),
    );
  }

  Widget _list(BuildContext context) => Material(
    color: context.frisk.surface,
    elevation: 10,
    shape: RoundedRectangleBorder(
      borderRadius: radius,
      side: BorderSide(color: context.frisk.line),
    ),
    clipBehavior: Clip.antiAlias,
    child: ConstrainedBox(
      constraints: BoxConstraints(
        maxHeight: (MediaQuery.sizeOf(context).height * 0.45).clamp(160, 420),
      ),
      child: ListView(
        shrinkWrap: true,
        padding: const EdgeInsets.symmetric(vertical: 6),
        children: [
          for (final h in widget.hints)
            InkWell(
              onTap: h.onTap,
              child: Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 14,
                  vertical: 10,
                ),
                child: Wrap(
                  spacing: 8,
                  runSpacing: 2,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  children: [
                    if (h.icon != null)
                      Icon(h.icon, size: 17, color: context.colors.primary),
                    Text(
                      h.title,
                      style: context.text.bodyMedium!.copyWith(
                        fontWeight: FontWeight.w700,
                        color: h.onTap == null
                            ? context.frisk.muted
                            : h.icon == null
                            ? null
                            : context.colors.primary,
                      ),
                    ),
                    if (h.badge != null) Tag(h.badge!, soft: true),
                    if (h.detail.isNotEmpty)
                      Text(h.detail, style: context.small),
                  ],
                ),
              ),
            ),
        ],
      ),
    ),
  );
}
