import 'dart:math' as math;
import 'dart:ui' as ui;

import 'package:material_ui/material_ui.dart';

import 'widgets.dart';

/// The sections in the menu.
enum Part { log, food, training, profile }

/// The parts of Mat, in the order of its tabs.
enum Food { recipes, groceries, out, plan }

/// The parts of Träning, in the order of its tabs.
enum Training { workouts, exercises }

/// What a page has buttons for: round ones floating at the top right on a phone, in the
/// page's head on a wide screen. A pencil changes it, ⋯ (`menu`) is for the rest.
class PageTool {
  const PageTool(this.icon, this.label, this.onTap, {this.quiet = false})
    : menu = const [];
  const PageTool.more(this.label, this.menu)
    : icon = Ic.more,
      onTap = null,
      quiet = true;
  final IconData icon;
  final String label;
  final VoidCallback? onTap;

  /// What to choose from in a small menu.
  final List<Cmd> menu;

  /// Only its icon on a wide screen too.
  final bool quiet;
}

/// The one thing to do on a page: the green button at the bottom right on a phone, last in
/// the page's head on a wide screen. With a `menu`: the ways to do it.
class PageAction {
  const PageAction(
    this.label,
    this.onTap, {
    this.icon = Ic.plusBold,
    this.menu = const [],
  });
  final String label;
  final VoidCallback? onTap;
  final IconData icon;
  final List<Cmd> menu;

  void run(BuildContext button) =>
      menu.isEmpty ? onTap?.call() : openCmds(button, menu);
}

class PageInfo {
  const PageInfo({
    required this.part,
    this.food,
    this.training,
    this.id,
    this.tools = const [],
    this.action,
    this.aside,
    this.search,
  });
  final Part part;
  final Food? food;
  final Training? training;

  /// "list/…" or "collection/…": marked in the menu.
  final String? id;
  final List<PageTool> tools;

  /// The green button.
  final PageAction? action;

  /// A second one at the bottom left.
  final PageAction? aside;
  final FocusNode? search;

  /// What can be seen of it: callbacks are new each time and don't count.
  Object get _looks => (
    part,
    food,
    training,
    id,
    tools.map((t) => '${t.icon.codePoint} ${t.label}').join('|'),
    action?.label,
    action?.icon,
    aside?.label,
    search,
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

  /// The menu at the side is only icons: then the pages show their tabs themselves.
  final folded = ValueNotifier(false);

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

  /// To a section's first page, at the tab it showed last if none is asked for.
  Future<void> go(Part p, {int? tab}) async {
    if (!await _home()) return;
    if (tab != null) tabs[p]!.value = tab;
    part.value = p;
  }

  Future<void> goFood(Food f) => go(Part.food, tab: f.index);
  Future<void> goTraining(Training t) => go(Part.training, tab: t.index);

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
    this.food,
    this.training,
    this.id,
    this.bar,
    this.back,
    this.onBack,
    this.title,
    this.sub,
    this.tools = const [],
    this.action,
    this.aside,
    this.search,
    this.maxWidth = 760,
    this.head = const [],
    this.children = const [],
    this.slivers,
    this.bleed = false,
    this.controller,
    this.bottom,
  });

  final Part part;

  /// Which part of Mat or Träning it belongs to: marked in the menu.
  final Food? food;
  final Training? training;
  final String? id;

  /// In place of the title on a phone: a sliver that may stay at the top.
  final Widget? bar;

  /// Where the way back leads ("Alla recept").
  final String? back;
  final VoidCallback? onBack;
  final String? title;

  /// Under the title.
  final Widget? sub;
  final List<PageTool> tools;
  final PageAction? action;

  /// A second button at the bottom left on a phone.
  final PageAction? aside;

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

  /// A button that stays under the page ("Spara").
  final Widget? bottom;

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
    food: widget.food,
    training: widget.training,
    id: widget.id,
    tools: widget.tools,
    action: widget.action,
    aside: widget.aside,
    search: widget.search,
  );

  void _back() {
    if (widget.onBack != null) return widget.onBack!();
    Navigator.maybePop(context);
  }

  /// What floats on a phone, on a wide screen.
  List<Widget> _buttons(BuildContext context) => [
    for (final t in widget.tools)
      Builder(
        builder: (button) {
          void tap() => t.menu.isEmpty ? t.onTap!() : openCmds(button, t.menu);
          return t.quiet
              ? IconButton(icon: Icon(t.icon), tooltip: t.label, onPressed: tap)
              : OutlinedButton.icon(
                  onPressed: tap,
                  icon: Icon(t.icon),
                  label: Text(t.label),
                );
        },
      ),
    if (widget.action case final a?)
      Builder(
        builder: (button) => FilledButton.icon(
          key: const ValueKey('action'),
          onPressed: () => a.run(button),
          icon: Icon(a.icon),
          label: Text(a.label),
        ),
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
    final buttons = narrow ? const <Widget>[] : _buttons(context);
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
                    Wrap(
                      spacing: 8,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: buttons,
                    ),
                ],
              );
        final page = CustomScrollView(
          controller: _scroll,
          slivers: [
            ?widget.bar,
            SliverToBoxAdapter(
              child: Padding(
                padding: EdgeInsets.fromLTRB(
                  side,
                  widget.bar != null
                      ? 0
                      : narrow
                      ? safe.top + 70
                      : 22,
                  side,
                  0,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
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
                            Wrap(
                              spacing: 8,
                              crossAxisAlignment: WrapCrossAlignment.center,
                              children: buttons,
                            ),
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
              padding: EdgeInsets.only(
                bottom: widget.bottom != null
                    ? 32
                    : narrow
                    ? 96 + safe.bottom
                    : 64,
              ),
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
              body: Stack(
                children: [
                  Positioned.fill(
                    child: widget.bottom == null
                        ? page
                        : Column(
                            children: [
                              Expanded(child: page),
                              _Bottom(side: side, child: widget.bottom!),
                            ],
                          ),
                  ),
                  // a page with a photo at the top has it under the clock
                  if (safe.top > 0 && widget.bar == null) _UnderClock(safe.top),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}

/// Behind the phone's own clock and signs: what is scrolled up there is gone, softly at the edge,
/// and never lies among them.
class _UnderClock extends StatelessWidget {
  const _UnderClock(this.height);
  final double height;
  static const _edge = 14.0;

  @override
  Widget build(BuildContext context) {
    final ground = Theme.of(context).scaffoldBackgroundColor;
    return Positioned(
      top: 0,
      left: 0,
      right: 0,
      height: height + _edge,
      child: IgnorePointer(
        child: DecoratedBox(
          decoration: BoxDecoration(
            gradient: LinearGradient(
              begin: Alignment.topCenter,
              end: Alignment.bottomCenter,
              stops: [0, height / (height + _edge), 1],
              colors: [ground, ground, ground.withValues(alpha: 0)],
            ),
          ),
        ),
      ),
    );
  }
}

/// Under a page: a line, and a button as wide as a phone.
class _Bottom extends StatelessWidget {
  const _Bottom({required this.side, required this.child});
  final double side;
  final Widget child;

  @override
  Widget build(BuildContext context) => DecoratedBox(
    decoration: BoxDecoration(
      color: context.frisk.surface,
      border: Border(top: BorderSide(color: context.frisk.line)),
    ),
    child: Padding(
      padding: EdgeInsets.fromLTRB(
        side,
        10,
        side,
        math.max(10, MediaQuery.paddingOf(context).bottom),
      ),
      child: Align(
        heightFactor: 1,
        alignment: Alignment.centerLeft,
        child: SizedBox(
          width: context.narrow ? double.infinity : 220,
          child: child,
        ),
      ),
    ),
  );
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

/// The parts of a page: "Recept | Ingredienser | Ute | Planera", "Dag | Trender". `count`
/// after a name: how many a search found there.
class PageTabs extends StatelessWidget {
  const PageTabs({
    super.key,
    required this.names,
    required this.at,
    required this.onTap,
    this.counts = const [],
  });
  final List<String> names;

  /// None: no one is picked (a search shows them all).
  final int? at;
  final ValueChanged<int> onTap;
  final List<int?> counts;

  @override
  Widget build(BuildContext context) => FittedBox(
    fit: BoxFit.scaleDown,
    alignment: Alignment.centerLeft,
    child: Row(
      spacing: 2,
      children: [
        for (final (i, name) in names.indexed)
          Semantics(
            button: true,
            selected: i == at,
            child: InkWell(
              customBorder: const StadiumBorder(),
              onTap: () => onTap(i),
              child: Container(
                height: 40,
                alignment: Alignment.center,
                padding: const EdgeInsets.symmetric(horizontal: 13),
                decoration: ShapeDecoration(
                  color: i == at ? context.colors.primaryContainer : null,
                  shape: const StadiumBorder(),
                ),
                child: Text.rich(
                  TextSpan(
                    text: name,
                    children: [
                      if (counts.elementAtOrNull(i) case final n?)
                        TextSpan(
                          text: ' $n',
                          style: context.even(context.small),
                        ),
                    ],
                  ),
                  style: context.text.titleSmall!.copyWith(
                    fontWeight: const FontWeight(650),
                    color: i == at
                        ? context.colors.primary
                        : context.frisk.muted,
                  ),
                ),
              ),
            ),
          ),
      ],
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
      Widget round(
        IconData icon,
        String label,
        void Function(BuildContext) onTap, {
        double size = 48,
      }) => Tooltip(
        message: label,
        child: Semantics(
          button: true,
          label: label,
          excludeSemantics: true,
          child: Builder(
            builder: (button) => InkWell(
              customBorder: const CircleBorder(),
              onTap: () => onTap(button),
              child: SizedBox.square(
                dimension: size,
                child: Icon(icon, size: 22),
              ),
            ),
          ),
        ),
      );
      Widget pill(PageAction a, PageAction? Function() of, {bool main = true}) {
        final button = Builder(
          builder: (button) => FilledButton.icon(
            key: ValueKey(main ? 'floating' : 'aside'),
            style: FilledButton.styleFrom(
              minimumSize: const Size(0, 52),
              padding: const EdgeInsets.symmetric(horizontal: 22),
              iconSize: 22,
              textStyle: context.text.titleSmall!.copyWith(fontSize: 16),
              backgroundColor: main ? null : context.frisk.surface,
              foregroundColor: main ? null : context.colors.primary,
              iconColor: main ? null : context.colors.primary,
              side: main ? null : BorderSide(color: context.frisk.line),
            ),
            // the page may have been built again since: its latest
            onPressed: () => of()?.run(button),
            icon: Icon(a.icon),
            label: Text(a.label),
          ),
        );
        return DecoratedBox(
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
          child: button,
        );
      }

      return Stack(
        children: [
          Positioned(
            top: math.max(10, safe.top),
            left: math.max(12, safe.left),
            child: Glass(child: round(Ic.menu, l.openMenu, (_) => onMenu())),
          ),
          if (now != null && now.tools.isNotEmpty)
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
                        round(t.icon, t.label, (button) {
                          final t = Frame.instance.now?.tools.elementAtOrNull(
                            i,
                          );
                          if (t == null) return;
                          t.menu.isEmpty
                              ? t.onTap!()
                              : openCmds(button, t.menu);
                        }, size: 44),
                    ],
                  ),
                ),
              ),
            ),
          if (now?.search != null && !typing)
            Positioned(
              left: 16,
              bottom: math.max(18, safe.bottom),
              child: Glass(
                child: round(Ic.search, l.search, (_) {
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
          if (now?.aside case final a? when !typing)
            Positioned(
              left: 16,
              bottom: math.max(18, safe.bottom),
              child: pill(a, () => Frame.instance.now?.aside, main: false),
            ),
          if (now?.action case final a? when !typing)
            Positioned(
              right: 16,
              bottom: math.max(18, safe.bottom),
              child: pill(a, () => Frame.instance.now?.action),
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
