import 'package:material_ui/material_ui.dart';

import 'collections/collection_page.dart';
import 'files/incoming.dart';
import 'library/library_page.dart';
import 'lists/list_page.dart';
import 'lists/lists_page.dart';
import 'log/log_page.dart';
import 'profile/profile_page.dart';
import 'recipes/recipes_page.dart';
import 'rust/api/about.dart';
import 'rust/api/app.dart' as core;
import 'rust/third_party/frisk_core/app/view.dart';
import 'ui/widgets.dart';

/// The frame of every page: the menu (always at the side on a wide screen, a drawer on a
/// phone) and the pages inside it.
class Shell extends StatefulWidget {
  const Shell({super.key, required this.about});
  final About about;

  @override
  State<Shell> createState() => _ShellState();
}

class _ShellState extends State<Shell> {
  final _scaffold = GlobalKey<ScaffoldState>();
  bool _folded = false;

  /// On a section's first page, where a swipe from the edge opens the menu; elsewhere it
  /// goes back.
  bool _first = true;

  @override
  void initState() {
    super.initState();
    core.choice(key: 'menu').then((v) {
      if (mounted) setState(() => _folded = v == 'folded');
    });
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) listenForFiles(context);
    });
  }

  void _depth() => WidgetsBinding.instance.addPostFrameCallback((_) {
    final first = !(Frame.instance.navigator.currentState?.canPop() ?? false);
    if (mounted && first != _first) setState(() => _first = first);
  });

  void _fold() {
    setState(() => _folded = !_folded);
    core.setChoice(key: 'menu', value: _folded ? 'folded' : null);
  }

  late final _pages = NavigatorPopHandler(
    onPopWithResult: (_) => Frame.instance.navigator.currentState?.maybePop(),
    child: Navigator(
      key: Frame.instance.navigator,
      observers: [_Depth(_depth), HeroController()],
      onGenerateRoute: (_) => MaterialPageRoute(
        builder: (_) => ValueListenableBuilder(
          valueListenable: Frame.instance.part,
          builder: (context, part, _) => Kept(
            at: part.index,
            children: [
              const RecipesPage(),
              const LibraryPage(),
              const LogPage(),
              ProfilePage(about: widget.about),
            ],
          ),
        ),
      ),
    ),
  );

  @override
  Widget build(BuildContext context) {
    final narrow = context.narrow;
    return Scaffold(
      key: _scaffold,
      drawerEnableOpenDragGesture: narrow && _first,
      drawer: !narrow
          ? null
          : Drawer(
              width: (MediaQuery.sizeOf(context).width * 0.86).clamp(0, 300),
              child: SideMenu(
                folded: false,
                onFold: () => _scaffold.currentState?.closeDrawer(),
                onGo: () => _scaffold.currentState?.closeDrawer(),
              ),
            ),
      // the pages keep their place in the tree, so turning a tablet loses nothing
      body: Row(
        children: [
          if (!narrow)
            Container(
              width: _folded ? 72 : 248,
              decoration: BoxDecoration(
                color: context.frisk.soft,
                border: Border(right: BorderSide(color: context.frisk.line)),
              ),
              child: SideMenu(folded: _folded, onFold: _fold, onGo: () {}),
            ),
          Expanded(
            key: const ValueKey('pages'),
            child: Stack(
              children: [
                Positioned.fill(child: _pages),
                if (narrow)
                  Positioned.fill(
                    child: FloatingButtons(
                      onMenu: () => _scaffold.currentState?.openDrawer(),
                    ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// Tells when a page opens or closes.
class _Depth extends NavigatorObserver {
  _Depth(this.changed);
  final VoidCallback changed;

  @override
  void didPush(Route<dynamic> route, Route<dynamic>? previousRoute) =>
      changed();
  @override
  void didPop(Route<dynamic> route, Route<dynamic>? previousRoute) => changed();
  @override
  void didRemove(Route<dynamic> route, Route<dynamic>? previousRoute) =>
      changed();
}

/// The menu: what to do here, the sections, the latest lists and collections, and me.
class SideMenu extends StatelessWidget {
  const SideMenu({
    super.key,
    required this.folded,
    required this.onFold,
    required this.onGo,
  });

  /// Only icons.
  final bool folded;
  final VoidCallback onFold;

  /// Something was chosen: the drawer closes.
  final VoidCallback onGo;

  PageAction _action(L10n l, PageInfo? now) =>
      now?.action ??
      switch (now?.part ?? Part.log) {
        Part.recipes => PageAction(
          l.newRecipe,
          () => Frame.instance.open(newRecipe),
        ),
        Part.library => PageAction(
          l.newGrocery,
          () => Frame.instance.open(newGrocery),
        ),
        Part.log => PageAction(l.logFood, () => logFood()),
        Part.profile => PageAction(
          l.newList,
          () => Frame.instance.open(newListPage),
        ),
      };

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final f = Frame.instance;
    return ListenableBuilder(
      listenable: Listenable.merge([f, f.part]),
      builder: (context, _) {
        final now = f.now;
        final part = now?.part ?? f.part.value;
        final action = _action(l, now);
        void go(VoidCallback run) {
          onGo();
          run();
        }

        return SafeArea(
          child: Loader<NavView>(
            load: core.nav,
            loading: const SizedBox.shrink(),
            builder: (context, nav) => Padding(
              padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  _head(context, l),
                  Expanded(
                    child: ListView(
                      padding: const EdgeInsets.symmetric(vertical: 14),
                      children: [
                        _Item(
                          key: const ValueKey('menu-action'),
                          icon: action.icon == Ic.plusBold
                              ? Ic.plusBold
                              : action.icon,
                          name: action.label,
                          folded: folded,
                          main: true,
                          onTap: () => go(action.onTap),
                        ),
                        for (final t in now?.tools ?? const <PageTool>[])
                          if (t.inMenu)
                            _Item(
                              icon: t.icon,
                              name: t.label,
                              folded: folded,
                              onTap: () => go(t.onTap),
                              onHold: t.onHold,
                            ),
                        const SizedBox(height: 14),
                        for (final (p, icon, name) in [
                          (Part.recipes, Ic.home, l.navRecipes),
                          (Part.library, Ic.leaf, l.navLibrary),
                          (Part.log, Ic.notebook, l.navLog),
                        ])
                          _Item(
                            key: ValueKey(p),
                            icon: icon,
                            name: name,
                            folded: folded,
                            on: part == p,
                            onTap: () => go(() => f.go(p)),
                          ),
                        if (!folded && nav.lists.isNotEmpty) ...[
                          _label(context, l.navLists),
                          for (final x in nav.lists)
                            _Item(
                              icon: x.left > 0 ? Ic.cart : Ic.check,
                              name: x.name,
                              small: true,
                              trailing: x.left > 0 ? '${x.left}' : null,
                              on: now?.id == 'list/${x.id}',
                              onTap: () =>
                                  go(() => f.open((c) => openList(c, x.id))),
                            ),
                        ],
                        if (!folded && nav.collections.isNotEmpty) ...[
                          _label(context, l.savedRecipes),
                          for (final x in nav.collections)
                            _Item(
                              icon: x.byDay ? Ic.calendar : Ic.bookmark,
                              name: x.name,
                              small: true,
                              on: now?.id == 'collection/${x.id}',
                              onTap: () => go(
                                () => f.open((c) => openCollection(c, x.id)),
                              ),
                            ),
                        ],
                      ],
                    ),
                  ),
                  const Divider(),
                  const SizedBox(height: 10),
                  _foot(context, l, nav.name, part == Part.profile, () {
                    go(() => f.go(Part.profile));
                  }),
                ],
              ),
            ),
          ),
        );
      },
    );
  }

  Widget _head(BuildContext context, L10n l) {
    final toggle = IconButton(
      icon: const Icon(Ic.sidebar),
      color: context.frisk.muted,
      tooltip: context.narrow
          ? l.close
          : folded
          ? l.unfoldMenu
          : l.foldMenu,
      onPressed: onFold,
    );
    return SizedBox(
      height: 44,
      child: folded
          ? Center(child: toggle)
          : Row(
              children: [
                const SizedBox(width: 6),
                ClipRRect(
                  borderRadius: BorderRadius.circular(9),
                  child: Image.asset('assets/icon.png', width: 34, height: 34),
                ),
                const SizedBox(width: 9),
                Expanded(
                  child: Text(
                    l.appName,
                    style: context.text.titleLarge!.copyWith(
                      color: context.colors.primary,
                      letterSpacing: -0.4,
                    ),
                  ),
                ),
                toggle,
              ],
            ),
    );
  }

  Widget _label(BuildContext context, String text) => Padding(
    padding: const EdgeInsets.fromLTRB(12, 18, 12, 4),
    child: Text(
      text,
      style: context.small.copyWith(fontSize: 12, fontWeight: FontWeight.w700),
    ),
  );

  Widget _foot(
    BuildContext context,
    L10n l,
    String name,
    bool on,
    VoidCallback onTap,
  ) {
    final who = CircleAvatar(
      radius: 16,
      backgroundColor: context.colors.primary,
      child: name.isEmpty
          ? Icon(Ic.user, size: 18, color: context.colors.onPrimary)
          : Text(
              name.characters.first.toUpperCase(),
              style: context.text.titleSmall!.copyWith(
                fontSize: 14,
                fontWeight: FontWeight.w800,
                color: context.colors.onPrimary,
              ),
            ),
    );
    final me = Semantics(
      button: true,
      selected: on,
      child: Material(
        color: on ? context.colors.primaryContainer : Colors.transparent,
        borderRadius: radius,
        child: InkWell(
          key: const ValueKey(Part.profile),
          borderRadius: radius,
          onTap: onTap,
          child: Padding(
            padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
            child: folded
                ? Tooltip(message: l.navProfile, child: who)
                : Row(
                    spacing: 10,
                    children: [
                      who,
                      Expanded(
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Text(
                              name.isEmpty ? l.navProfile : name,
                              overflow: TextOverflow.ellipsis,
                              style: context.text.titleSmall,
                            ),
                            Text(
                              name.isEmpty
                                  ? l.navLists
                                  : '${l.navProfile} · ${l.navLists}',
                              overflow: TextOverflow.ellipsis,
                              style: context.small.copyWith(fontSize: 12),
                            ),
                          ],
                        ),
                      ),
                    ],
                  ),
          ),
        ),
      ),
    );
    final look = ValueListenableBuilder(
      valueListenable: Look.mode,
      builder: (context, mode, _) => IconButton(
        icon: Icon(Look.icon),
        color: context.frisk.muted,
        tooltip: switch (mode) {
          ThemeMode.system => l.lookAuto,
          ThemeMode.light => l.lookLight,
          ThemeMode.dark => l.lookDark,
        },
        onPressed: Look.next,
      ),
    );
    return folded
        ? Column(spacing: 4, children: [me, look])
        : Row(
            children: [
              Expanded(child: me),
              look,
            ],
          );
  }
}

class _Item extends StatelessWidget {
  const _Item({
    super.key,
    required this.icon,
    required this.name,
    required this.onTap,
    this.onHold,
    this.on = false,
    this.folded = false,
    this.main = false,
    this.small = false,
    this.trailing,
  });
  final IconData icon;
  final String name;
  final VoidCallback onTap;
  final VoidCallback? onHold;
  final bool on, folded, main, small;
  final String? trailing;

  @override
  Widget build(BuildContext context) {
    final narrow = context.narrow;
    final color = on ? context.colors.primary : context.colors.onSurface;
    final mark = main
        ? Container(
            width: 24,
            height: 24,
            decoration: BoxDecoration(
              color: context.colors.primary,
              shape: BoxShape.circle,
            ),
            child: Icon(icon, size: 18, color: context.colors.onPrimary),
          )
        : Icon(
            icon,
            size: small ? 16 : 20,
            color: on ? context.colors.primary : context.frisk.muted,
          );
    final row = Material(
      color: on ? context.colors.primaryContainer : Colors.transparent,
      borderRadius: BorderRadius.circular(10),
      child: InkWell(
        borderRadius: BorderRadius.circular(10),
        onTap: onTap,
        onLongPress: onHold,
        onSecondaryTap: onHold,
        child: Container(
          height: small ? (narrow ? 40 : 34) : (narrow ? 46 : 40),
          padding: folded
              ? EdgeInsets.zero
              // the round is wider than an icon: the names still begin at one line
              : EdgeInsets.only(left: main ? 10 : 12, right: 12),
          alignment: folded ? Alignment.center : null,
          child: folded
              ? mark
              : Row(
                  children: [
                    mark,
                    SizedBox(width: small ? 9 : 12),
                    Expanded(
                      child: Text(
                        name,
                        overflow: TextOverflow.ellipsis,
                        maxLines: 1,
                        style: context.text.bodyMedium!.copyWith(
                          fontSize: (small ? 14 : 15) + (narrow ? 1 : 0),
                          color: color,
                          fontWeight: on || main
                              ? FontWeight.w700
                              : FontWeight.w500,
                        ),
                      ),
                    ),
                    if (trailing != null)
                      Text(
                        trailing!,
                        style: context.small.copyWith(
                          fontSize: 12,
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                  ],
                ),
        ),
      ),
    );
    return Semantics(
      button: true,
      selected: on,
      child: Padding(
        padding: EdgeInsets.symmetric(vertical: small ? 0.5 : 1),
        child: folded ? Tooltip(message: name, child: row) : row,
      ),
    );
  }
}
