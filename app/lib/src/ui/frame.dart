import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'widgets.dart';

/// The sections in the menu.
enum Part { recipes, library, log, profile }

/// What a page has buttons for: round ones floating at the top right on a phone, in the
/// page's head on a wide screen.
class PageTool {
  const PageTool(
    this.icon,
    this.label,
    this.onTap, {
    this.onHold,
    this.count = 0,
    this.inMenu = false,
    this.quiet = false,
    this.main = false,
  });
  final IconData icon;
  final String label;
  final VoidCallback onTap;
  final VoidCallback? onHold;

  /// Shown on it when more than 0.
  final int count;

  /// Also in the menu, under the page's action.
  final bool inMenu;

  /// Only its icon on a wide screen too.
  final bool quiet;

  /// Green on a wide screen.
  final bool main;
}

/// The one thing to do on a page: the green button at the bottom right on a phone, first
/// in the menu.
class PageAction {
  const PageAction(this.label, this.onTap, {this.icon = Ic.plusBold});
  final String label;
  final VoidCallback onTap;
  final IconData icon;
}

class PageInfo {
  const PageInfo({
    required this.part,
    this.id,
    this.tools = const [],
    this.action,
    this.floating,
    this.search,
    this.covered = false,
  });
  final Part part;

  /// "list/…" or "collection/…": marked in the menu.
  final String? id;
  final List<PageTool> tools;

  /// In the menu; none: the section's own.
  final PageAction? action;

  /// The green button.
  final PageAction? floating;
  final FocusNode? search;

  /// Something lies over the page: only the green button shows.
  final bool covered;

  /// What can be seen of it: callbacks are new each time and don't count.
  Object get _looks => (
    part,
    id,
    tools
        .map((t) => '${t.icon.codePoint} ${t.label} ${t.count} ${t.inMenu}')
        .join('|'),
    action?.label,
    floating?.label,
    floating?.icon,
    search,
    covered,
  );
}

/// What is around the pages: the menu and the floating buttons. The page showing says
/// what it has (`AppPage`), and the pages open inside it, so it stays.
class Frame extends ChangeNotifier {
  Frame._();
  static final instance = Frame._();

  final navigator = GlobalKey<NavigatorState>();
  final part = ValueNotifier(Part.log);

  /// Which of its tabs each section shows.
  final tabs = {for (final p in Part.values) p: ValueNotifier(0)};

  /// Asked before leaving a page by the menu: true when it may go.
  Future<bool> Function()? guard;

  PageInfo? now;
  Object? _by;

  void _show(Object page, PageInfo info) {
    final same = now?._looks == info._looks;
    now = info;
    _by = page;
    if (!same) notifyListeners();
  }

  void _gone(Object page) {
    if (_by == page) _by = null;
  }

  Future<bool> _home() async {
    if (guard != null && !await guard!()) return false;
    navigator.currentState?.popUntil((r) => r.isFirst);
    return true;
  }

  /// To a section's first page.
  Future<void> go(Part p, {int tab = 0}) async {
    if (!await _home()) return;
    tabs[p]!.value = tab;
    part.value = p;
  }

  /// From the menu: a page of its own, straight from the start.
  Future<void> open(void Function(BuildContext) push) async {
    if (!await _home()) return;
    final c = navigator.currentContext;
    if (c != null && c.mounted) push(c);
  }
}

/// Opens a page inside the frame, wherever it is asked from.
Future<T?> pushPage<T>(BuildContext context, WidgetBuilder builder) =>
    (Frame.instance.navigator.currentState ?? Navigator.of(context)).push<T>(
      MaterialPageRoute(builder: builder),
    );

/// Opens something that takes the whole screen (the camera).
Future<T?> pushFull<T>(BuildContext context, WidgetBuilder builder) =>
    Navigator.of(
      context,
      rootNavigator: true,
    ).push<T>(MaterialPageRoute(fullscreenDialog: true, builder: builder));

/// Whether what is inside can be seen: a section or a tab kept while another shows.
class Showing extends InheritedWidget {
  const Showing({super.key, required this.on, required super.child});
  final bool on;

  static bool of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<Showing>()?.on ?? true;

  @override
  bool updateShouldNotify(Showing old) => old.on != on;
}

/// Keeps every child there has been, shows one.
class Kept extends StatefulWidget {
  const Kept({super.key, required this.at, required this.children});
  final int at;
  final List<Widget> children;

  @override
  State<Kept> createState() => _KeptState();
}

class _KeptState extends State<Kept> {
  final _seen = <int>{};

  @override
  Widget build(BuildContext context) {
    _seen.add(widget.at);
    final on = Showing.of(context);
    return IndexedStack(
      index: widget.at,
      children: [
        for (final (i, c) in widget.children.indexed)
          _seen.contains(i)
              ? Showing(on: on && i == widget.at, child: c)
              : const SizedBox.shrink(),
      ],
    );
  }
}

/// A page: a way back, its name, what can be done, and what is on it. Everything scrolls;
/// the buttons don't.
class AppPage extends StatefulWidget {
  const AppPage({
    super.key,
    required this.part,
    this.id,
    this.tabs,
    this.back,
    this.onBack,
    this.title,
    this.sub,
    this.tools = const [],
    this.wide,
    this.action,
    this.floating,
    this.floats = true,
    this.search,
    this.maxWidth = 760,
    this.head = const [],
    this.children = const [],
    this.slivers,
    this.bleed = false,
    this.controller,
    this.over,
    this.covered = false,
  });

  final Part part;
  final String? id;

  /// Over everything: the section's pages (`PageTabs`).
  final Widget? tabs;

  /// Where the way back leads ("Alla recept").
  final String? back;
  final VoidCallback? onBack;
  final String? title;

  /// Under the title.
  final Widget? sub;
  final List<PageTool> tools;

  /// The buttons on a wide screen, when they aren't the tools.
  final List<Widget>? wide;
  final PageAction? action;

  /// The green button when it isn't the action.
  final PageAction? floating;
  final bool floats;

  /// The page's search box: a floating button leads to it.
  final FocusNode? search;
  final double maxWidth;

  /// First on the page, and always there however far it is scrolled.
  final List<Widget> head;
  final List<Widget> children;

  /// In place of `children`, for long pages.
  final List<Widget>? slivers;

  /// The slivers take the whole width (`PageSide` says what is beside the page).
  final bool bleed;
  final ScrollController? controller;

  /// On top of the page (an ingredient panel).
  final Widget? over;

  /// `over` shows: the menu and the tools wait under it.
  final bool covered;

  @override
  State<AppPage> createState() => _AppPageState();
}

/// The room at each side of a page that `bleed`s.
class PageSide extends InheritedWidget {
  const PageSide({
    super.key,
    required this.side,
    required this.width,
    required super.child,
  });
  final double side, width;

  static PageSide of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<PageSide>()!;

  @override
  bool updateShouldNotify(PageSide old) =>
      old.side != side || old.width != width;
}

class _AppPageState extends State<AppPage> {
  final _own = ScrollController();
  ScrollController get _scroll => widget.controller ?? _own;

  @override
  void dispose() {
    Frame.instance._gone(this);
    _own.dispose();
    super.dispose();
  }

  PageInfo get _info => PageInfo(
    part: widget.part,
    id: widget.id,
    tools: widget.tools,
    action: widget.action,
    floating: widget.floats ? widget.floating ?? widget.action : null,
    search: widget.search,
    covered: widget.covered,
  );

  void _back() {
    if (widget.onBack != null) return widget.onBack!();
    Navigator.maybePop(context);
  }

  /// What floats on a phone, on a wide screen.
  List<Widget> _buttons(BuildContext context) => [
    for (final t in widget.tools)
      if (t.quiet)
        IconButton(icon: Icon(t.icon), tooltip: t.label, onPressed: t.onTap)
      else if (t.main)
        FilledButton.icon(
          onPressed: t.onTap,
          onLongPress: t.onHold,
          icon: Icon(t.icon),
          label: Text(t.label),
        )
      else
        OutlinedButton.icon(
          onPressed: t.onTap,
          onLongPress: t.onHold,
          icon: Icon(t.icon),
          label: Text(t.count > 0 ? '${t.label}  ${t.count}' : t.label),
        ),
  ];

  @override
  Widget build(BuildContext context) {
    final on = (ModalRoute.isCurrentOf(context) ?? true) && Showing.of(context);
    if (on) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) Frame.instance._show(this, _info);
      });
    }
    final narrow = context.narrow;
    final safe = MediaQuery.viewPaddingOf(context);
    final buttons = narrow
        ? const <Widget>[]
        : widget.wide ?? _buttons(context);
    return LayoutBuilder(
      builder: (context, box) {
        final edge = narrow ? 16.0 : 20.0;
        final side = math.max(edge, (box.maxWidth - widget.maxWidth) / 2);
        Widget pad(Widget sliver) => SliverPadding(
          padding: EdgeInsets.symmetric(horizontal: side),
          sliver: sliver,
        );
        final titleRow = widget.title == null
            ? null
            : Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(child: PageTitle(widget.title!)),
                  if (widget.back == null && buttons.isNotEmpty)
                    Wrap(spacing: 8, children: buttons),
                ],
              );
        final page = CustomScrollView(
          controller: _scroll,
          slivers: [
            SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.fromLTRB(
                  side,
                  narrow ? safe.top + 70 : 22,
                  side,
                  0,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (widget.tabs != null) ...[
                      Align(
                        alignment: Alignment.centerLeft,
                        child: widget.tabs!,
                      ),
                      const SizedBox(height: 16),
                    ],
                    if (widget.back != null)
                      Padding(
                        padding: const EdgeInsets.only(bottom: 10),
                        child: Row(
                          children: [
                            Expanded(
                              child: Align(
                                alignment: Alignment.centerLeft,
                                child: BackLink(widget.back!, onTap: _back),
                              ),
                            ),
                            Wrap(spacing: 8, children: buttons),
                          ],
                        ),
                      ),
                    ?titleRow,
                    if (widget.sub != null) ...[
                      const SizedBox(height: 6),
                      widget.sub!,
                    ],
                    if (widget.title != null) const SizedBox(height: 16),
                    ...widget.head,
                  ],
                ),
              ),
            ),
            if (widget.slivers == null)
              pad(SliverList.list(children: widget.children))
            else
              for (final s in widget.slivers!) widget.bleed ? s : pad(s),
            SliverPadding(
              padding: EdgeInsets.only(bottom: narrow ? 96 + safe.bottom : 64),
            ),
          ],
        );
        return PageSide(
          side: side,
          width: box.maxWidth,
          // a tap on an iPhone's clock scrolls up
          child: PrimaryScrollController(
            controller: _scroll,
            child: Scaffold(
              resizeToAvoidBottomInset: false,
              body: widget.over == null
                  ? page
                  : Stack(
                      children: [
                        page,
                        Positioned.fill(child: widget.over!),
                      ],
                    ),
            ),
          ),
        );
      },
    );
  }
}

class PageTitle extends StatelessWidget {
  const PageTitle(this.text, {super.key});
  final String text;

  @override
  Widget build(BuildContext context) => Semantics(
    header: true,
    child: Text(
      text,
      style: context.text.headlineLarge!.copyWith(
        fontSize: context.narrow ? 30 : 40,
      ),
    ),
  );
}

/// "← Alla recept"
class BackLink extends StatelessWidget {
  const BackLink(this.text, {super.key, required this.onTap});
  final String text;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) => TextButton(
    key: const ValueKey('back'),
    onPressed: onTap,
    style: TextButton.styleFrom(
      padding: const EdgeInsets.only(right: 10, top: 6, bottom: 6),
    ),
    child: Row(
      mainAxisSize: MainAxisSize.min,
      spacing: 5,
      children: [
        // the font's own arrow: as heavy as the words, and on their line
        const ExcludeSemantics(
          child: Text('←', style: TextStyle(fontSize: 19, height: 1.1)),
        ),
        Flexible(child: Text(text, overflow: TextOverflow.ellipsis)),
      ],
    ),
  );
}

/// The pages of a section: "Alla recept | Sparade".
class PageTabs extends StatelessWidget {
  const PageTabs(this.part, this.tabs, {super.key});
  final Part part;
  final List<(IconData, String)> tabs;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: Frame.instance.tabs[part]!,
    builder: (context, at, _) => SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        spacing: 6,
        children: [
          for (final (i, (icon, name)) in tabs.indexed)
            Semantics(
              button: true,
              selected: i == at,
              child: InkWell(
                customBorder: const StadiumBorder(),
                onTap: () => Frame.instance.tabs[part]!.value = i,
                child: Container(
                  constraints: const BoxConstraints(minHeight: 40),
                  padding: const EdgeInsets.symmetric(horizontal: 16),
                  decoration: ShapeDecoration(
                    color: i == at ? context.colors.primaryContainer : null,
                    shape: StadiumBorder(
                      side: BorderSide(
                        color: i == at
                            ? context.colors.primaryContainer
                            : context.frisk.line,
                      ),
                    ),
                  ),
                  child: Row(
                    spacing: 7,
                    children: [
                      Icon(
                        icon,
                        size: 18,
                        color: i == at
                            ? context.colors.primary
                            : context.frisk.muted,
                      ),
                      Text(
                        name,
                        style: context.text.titleSmall!.copyWith(
                          fontWeight: FontWeight.w600,
                          color: i == at
                              ? context.colors.primary
                              : context.frisk.muted,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
        ],
      ),
    ),
  );
}

/// The see-through round of the floating buttons.
class Glass extends StatelessWidget {
  const Glass({super.key, required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: const ShapeDecoration(
      shape: StadiumBorder(),
      shadows: [
        BoxShadow(
          color: Color(0x33000000),
          blurRadius: 16,
          offset: Offset(0, 4),
        ),
      ],
    ),
    child: ClipRRect(
      borderRadius: BorderRadius.circular(99),
      child: BackdropFilter(
        filter: ui.ImageFilter.blur(sigmaX: 14, sigmaY: 14),
        child: DecoratedBox(
          decoration: ShapeDecoration(
            color: context.frisk.surface.withValues(alpha: 0.8),
            shape: StadiumBorder(side: BorderSide(color: context.frisk.line)),
          ),
          child: Material(type: MaterialType.transparency, child: child),
        ),
      ),
    ),
  );
}

/// The buttons that float over the pages on a phone.
class FloatingButtons extends StatelessWidget {
  const FloatingButtons({super.key, required this.onMenu});
  final VoidCallback onMenu;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Frame.instance,
    builder: (context, _) {
      final l = context.l10n;
      final now = Frame.instance.now;
      final safe = MediaQuery.viewPaddingOf(context);
      final typing = MediaQuery.viewInsetsOf(context).bottom > 0;
      final covered = now?.covered ?? false;
      Widget round(
        IconData icon,
        String label,
        VoidCallback onTap, {
        double size = 48,
        VoidCallback? onHold,
        int count = 0,
      }) => Tooltip(
        message: label,
        // a press and hold is for the button's own menu
        triggerMode: onHold == null ? null : TooltipTriggerMode.manual,
        child: Semantics(
          button: true,
          label: label,
          excludeSemantics: true,
          child: InkWell(
            customBorder: const CircleBorder(),
            onTap: onTap,
            onLongPress: onHold,
            onSecondaryTap: onHold,
            child: SizedBox.square(
              dimension: size,
              child: Stack(
                alignment: Alignment.center,
                children: [
                  Icon(icon, size: 22),
                  if (count > 0)
                    Positioned(top: 2, right: 2, child: CountDot(count)),
                ],
              ),
            ),
          ),
        ),
      );
      return Stack(
        children: [
          if (!covered)
            Positioned(
              top: math.max(10, safe.top),
              left: math.max(12, safe.left),
              child: Glass(child: round(Ic.menu, l.openMenu, onMenu)),
            ),
          if (!covered && now != null && now.tools.isNotEmpty)
            Positioned(
              top: math.max(10, safe.top),
              right: math.max(12, safe.right),
              child: Glass(
                child: Padding(
                  padding: const EdgeInsets.all(2),
                  child: Row(
                    spacing: 2,
                    children: [
                      for (final (i, t) in now.tools.indexed)
                        round(
                          t.icon,
                          t.label,
                          () => Frame.instance.now?.tools
                              .elementAtOrNull(i)
                              ?.onTap(),
                          onHold: t.onHold == null
                              ? null
                              : () => Frame.instance.now?.tools
                                    .elementAtOrNull(i)
                                    ?.onHold
                                    ?.call(),
                          size: 44,
                          count: t.count,
                        ),
                    ],
                  ),
                ),
              ),
            ),
          if (!covered && now?.search != null && !typing)
            Positioned(
              left: 16,
              bottom: math.max(18, safe.bottom),
              child: Glass(
                child: round(Ic.search, l.search, () {
                  final node = Frame.instance.now?.search;
                  if (node?.context == null) return;
                  Scrollable.ensureVisible(
                    node!.context!,
                    alignment: 0.3,
                    duration: const Duration(milliseconds: 250),
                  );
                  node.requestFocus();
                }, size: 52),
              ),
            ),
          if (now?.floating != null && !typing)
            Positioned(
              right: 16,
              bottom: math.max(18, safe.bottom),
              child: DecoratedBox(
                decoration: const ShapeDecoration(
                  shape: StadiumBorder(),
                  shadows: [
                    BoxShadow(
                      color: Color(0x55000000),
                      blurRadius: 20,
                      offset: Offset(0, 6),
                    ),
                  ],
                ),
                child: FilledButton.icon(
                  key: const ValueKey('floating'),
                  style: FilledButton.styleFrom(
                    minimumSize: const Size(0, 52),
                    padding: const EdgeInsets.symmetric(horizontal: 22),
                    iconSize: 22,
                    textStyle: context.text.titleSmall!.copyWith(fontSize: 16),
                  ),
                  onPressed: () => Frame.instance.now?.floating?.onTap(),
                  icon: Icon(now!.floating!.icon),
                  label: Text(now.floating!.label),
                ),
              ),
            ),
        ],
      );
    },
  );
}

/// How many, in a green round.
class CountDot extends StatelessWidget {
  const CountDot(this.count, {super.key, this.soft = false});
  final int count;

  /// Pale: a fact, not something to notice.
  final bool soft;

  @override
  Widget build(BuildContext context) => Container(
    constraints: const BoxConstraints(minWidth: 18, minHeight: 18),
    padding: const EdgeInsets.symmetric(horizontal: 5),
    alignment: Alignment.center,
    decoration: ShapeDecoration(
      color: soft ? context.colors.primaryContainer : context.colors.primary,
      shape: const StadiumBorder(),
    ),
    child: Text(
      '$count',
      style: context.text.labelSmall!.copyWith(
        fontSize: 11,
        letterSpacing: 0,
        height: 1.1,
        color: soft ? context.colors.primary : context.colors.onPrimary,
      ),
    ),
  );
}
