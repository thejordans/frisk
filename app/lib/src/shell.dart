import 'package:material_ui/material_ui.dart';

import 'collections/collection_page.dart';
import 'files/incoming.dart';
import 'food/food_page.dart';
import 'lists/list_page.dart';
import 'log/log_page.dart';
import 'profile/profile_page.dart';
import 'rust/api/about.dart';
import 'rust/api/app.dart' as core;
import 'rust/third_party/frisk_core/app/view.dart';
import 'training/train_page.dart';
import 'training/trainer.dart';
import 'training/training_page.dart';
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

  /// On a section's first page, where a swipe from the edge opens the menu; elsewhere it
  /// goes back.
  bool _first = true;

  @override
  void initState() {
    super.initState();
    core.choice(key: 'menu').then((v) {
      if (v == 'folded') Frame.instance.folded.value = true;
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
    final folded = Frame.instance.folded;
    folded.value = !folded.value;
    core.setChoice(key: 'menu', value: folded.value ? 'folded' : null);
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
              const LogPage(),
              const FoodPage(),
              const TrainingPage(),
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
            ValueListenableBuilder(
              valueListenable: Frame.instance.folded,
              builder: (context, folded, _) => Container(
                width: folded ? 72 : 248,
                decoration: BoxDecoration(
                  color: context.frisk.soft,
                  border: Border(right: BorderSide(color: context.frisk.line)),
                ),
                child: SideMenu(folded: folded, onFold: _fold, onGo: () {}),
              ),
            ),
          Expanded(
            key: const ValueKey('pages'),
            child: Column(
              children: [
                Expanded(
                  child: _OverBar(
                    child: Stack(
                      children: [
                        Positioned.fill(child: _pages),
                        if (narrow)
                          Positioned.fill(
                            child: FloatingButtons(
                              onMenu: () =>
                                  _scaffold.currentState?.openDrawer(),
                            ),
                          ),
                      ],
                    ),
                  ),
                ),
                const TrainBar(),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

/// What is over the bar of a workout going on: the bar has the bottom of the phone, so
/// nothing over it makes room for that.
class _OverBar extends StatelessWidget {
  const _OverBar({required this.child});
  final Widget child;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Trainer.instance,
    builder: (context, _) {
      final media = MediaQuery.of(context);
      final bar = Trainer.instance.now != null && media.viewInsets.bottom == 0;
      return MediaQuery(
        data: !bar
            ? media
            : media.copyWith(
                padding: media.padding.copyWith(bottom: 0),
                viewPadding: media.viewPadding.copyWith(bottom: 0),
              ),
        child: child,
      );
    },
  );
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

/// The menu, only for going places: the sections (with the parts of Mat on a wide
/// screen), this week's menu, the next and what is left to buy, and me.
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

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final f = Frame.instance;
    return ListenableBuilder(
      listenable: Listenable.merge([
        f,
        f.part,
        f.tabs[Part.food],
        f.tabs[Part.training],
      ]),
      builder: (context, _) {
        final now = f.now;
        final part = now?.part ?? f.part.value;
        void go(VoidCallback run) {
          onGo();
          run();
        }

        return SafeArea(
          child: Loader<NavView>(
            load: () => core.nav(today: today()),
            loading: const SizedBox.shrink(),
            builder: (context, nav) {
              final shortcuts = [
                for (final x in nav.collections)
                  (
                    'collection/${x.id}',
                    Ic.calendar,
                    x,
                    (BuildContext c) => openCollection(c, x.id),
                  ),
                for (final x in nav.lists)
                  (
                    'list/${x.id}',
                    Ic.cart,
                    x,
                    (BuildContext c) => openList(c, x.id),
                  ),
              ];
              // one place is marked, the nearest
              final near = shortcuts.any((s) => s.$1 == now?.id);
              final parts = !folded && !context.narrow;
              return Padding(
                padding: const EdgeInsets.symmetric(
                  horizontal: 10,
                  vertical: 12,
                ),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    _head(context, l),
                    Expanded(
                      child: ListView(
                        padding: const EdgeInsets.symmetric(vertical: 14),
                        children: [
                          _Item(
                            key: const ValueKey(Part.log),
                            icon: Ic.notebook,
                            name: l.navLog,
                            folded: folded,
                            on: part == Part.log,
                            onTap: () => go(() => f.go(Part.log, tab: 0)),
                          ),
                          _Item(
                            key: const ValueKey(Part.food),
                            icon: Ic.utensils,
                            name: l.navFood,
                            folded: folded,
                            on:
                                part == Part.food &&
                                !near &&
                                !(parts && now?.food != null),
                            onTap: () => go(() {
                              FoodQuery.instance.clear();
                              f.go(Part.food);
                            }),
                          ),
                          if (parts)
                            for (final x in Food.values)
                              _Item(
                                key: ValueKey(x),
                                name: foodName(l, x),
                                on:
                                    part == Part.food &&
                                    !near &&
                                    now?.food == x,
                                onTap: () => go(() {
                                  FoodQuery.instance.clear();
                                  f.goFood(x);
                                }),
                              ),
                          _Item(
                            key: const ValueKey(Part.training),
                            icon: Ic.dumbbell,
                            name: l.navTraining,
                            folded: folded,
                            on:
                                part == Part.training &&
                                !(parts && now?.training != null),
                            onTap: () => go(() {
                              TrainingQuery.instance.clear();
                              f.go(Part.training);
                            }),
                          ),
                          if (parts)
                            for (final x in Training.values)
                              _Item(
                                key: ValueKey(x),
                                name: trainingName(l, x),
                                on: part == Part.training && now?.training == x,
                                onTap: () => go(() {
                                  TrainingQuery.instance.clear();
                                  f.goTraining(x);
                                }),
                              ),
                          if (!folded && shortcuts.isNotEmpty) ...[
                            _label(context, l.rightNow),
                            for (final (id, icon, x, open) in shortcuts)
                              _Item(
                                icon: icon,
                                name: x.name,
                                small: true,
                                trailing: x.left > 0 ? '${x.left}' : null,
                                on: now?.id == id,
                                onTap: () => go(() => f.open(open)),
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
              );
            },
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
                            if (name.isNotEmpty)
                              Text(
                                l.navProfile,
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
    this.icon,
    required this.name,
    required this.onTap,
    this.on = false,
    this.folded = false,
    this.small = false,
    this.trailing,
  });

  /// None: a part of the section above it.
  final IconData? icon;
  final String name;
  final VoidCallback onTap;
  final bool on, folded, small;
  final String? trailing;

  @override
  Widget build(BuildContext context) {
    final narrow = context.narrow;
    final color = on ? context.colors.primary : context.colors.onSurface;
    final mark = icon == null
        ? const SizedBox(width: 20)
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
        child: Container(
          height: small || icon == null
              ? (narrow ? 40 : 34)
              : (narrow ? 46 : 40),
          padding: folded
              ? EdgeInsets.zero
              : const EdgeInsets.symmetric(horizontal: 12),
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
                          fontWeight: on ? FontWeight.w700 : FontWeight.w500,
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
