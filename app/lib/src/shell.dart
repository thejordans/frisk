import 'package:material_ui/material_ui.dart';

import 'files/incoming.dart';
import 'library/library_page.dart';
import 'lists/lists_page.dart';
import 'log/log_page.dart';
import 'profile/profile_page.dart';
import 'recipes/recipes_page.dart';
import 'rust/api/about.dart';
import 'ui/widgets.dart';

/// The five sections: a bar at the bottom on phones, a rail at the side when wide.
class Shell extends StatefulWidget {
  const Shell({super.key, required this.about});
  final About about;

  @override
  State<Shell> createState() => _ShellState();
}

class _ShellState extends State<Shell> {
  int _at = 0;

  /// Sections opened so far: the others aren't built (or read) until then.
  final _seen = {0};

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) listenForFiles(context);
    });
  }

  void _go(int i) => setState(() {
    _at = i;
    _seen.add(i);
  });

  @override
  Widget build(BuildContext context) {
    final l = context.l10n;
    final wide = MediaQuery.sizeOf(context).width >= 760;
    final sections = [
      (
        l.navLog,
        Icons.local_fire_department_outlined,
        Icons.local_fire_department,
      ),
      (l.navRecipes, Icons.menu_book_outlined, Icons.menu_book),
      (l.navLists, Icons.shopping_cart_outlined, Icons.shopping_cart),
      (l.navLibrary, Icons.eco_outlined, Icons.eco),
      (l.navProfile, Icons.person_outline, Icons.person),
    ];
    final pages = [
      const LogPage(),
      const RecipesPage(),
      const ListsPage(),
      const LibraryPage(),
      ProfilePage(about: widget.about),
    ];
    final body = IndexedStack(
      index: _at,
      children: [
        for (var i = 0; i < pages.length; i++)
          _seen.contains(i) ? pages[i] : const SizedBox.shrink(),
      ],
    );
    return Scaffold(
      body: wide
          ? Row(
              children: [
                NavigationRail(
                  selectedIndex: _at,
                  onDestinationSelected: _go,
                  extended: MediaQuery.sizeOf(context).width >= 1100,
                  labelType: MediaQuery.sizeOf(context).width >= 1100
                      ? NavigationRailLabelType.none
                      : NavigationRailLabelType.all,
                  destinations: [
                    for (final (name, icon, on) in sections)
                      NavigationRailDestination(
                        icon: Icon(icon),
                        selectedIcon: Icon(on),
                        label: Text(name),
                      ),
                  ],
                ),
                Expanded(child: body),
              ],
            )
          : body,
      bottomNavigationBar: wide
          ? null
          : NavigationBar(
              selectedIndex: _at,
              onDestinationSelected: _go,
              destinations: [
                for (final (name, icon, on) in sections)
                  NavigationDestination(
                    icon: Icon(icon),
                    selectedIcon: Icon(on),
                    label: name,
                  ),
              ],
            ),
    );
  }
}
