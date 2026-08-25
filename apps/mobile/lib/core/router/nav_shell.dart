import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';

import '../../l10n/l10n.dart';
import 'app_router.dart';

/// Constitution breakpoint grid (dp): Compact < 600, Medium 600-840,
/// Expanded >= 840. The shell switches navigation affordance at 600 and
/// extends rail labels at 840.
const double kNavCompactMaxWidth = 600;
const double kNavExpandedMinWidth = 840;

/// Adaptive navigation shell mandated by the PyCentric constitution
/// (Responsive & Adaptive Multi-Platform Layouts).
///
/// LayoutBuilder-driven breakpoint switch:
/// - Compact (< [kNavCompactMaxWidth]): Material 3 [NavigationBar] docked at
///   the bottom.
/// - Medium/Expanded (>= [kNavCompactMaxWidth]): [NavigationRail] with the
///   same destinations; labels extend inline once the width reaches
///   [kNavExpandedMinWidth].
///
/// The routed child (dashboard / containers / servers) is rendered beside or
/// above the chrome; detail and log routes live outside this shell and are
/// pushed full-screen by go_router.
class NavShell extends StatelessWidget {
  const NavShell({super.key, required this.child});

  final Widget child;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final selectedIndex = _selectedIndexFor(
      GoRouterState.of(context).matchedLocation,
    );
    final labels = [
      l10n.navDashboard,
      l10n.navContainers,
      l10n.navServers,
    ];
    final selectedIcons = [
      Icons.dashboard_rounded,
      Icons.inventory_2_rounded,
      Icons.settings_rounded,
    ];
    final icons = [
      Icons.dashboard_outlined,
      Icons.inventory_2_outlined,
      Icons.settings_outlined,
    ];

    return LayoutBuilder(
      builder: (context, constraints) {
        final width = constraints.maxWidth;
        void onSelected(int index) => _go(context, index);
        if (width < kNavCompactMaxWidth) {
          return Scaffold(
            body: child,
            bottomNavigationBar: NavigationBar(
              selectedIndex: selectedIndex,
              onDestinationSelected: onSelected,
              destinations: <Widget>[
                for (var i = 0; i < labels.length; i++)
                  NavigationDestination(
                    icon: Icon(icons[i]),
                    selectedIcon: Icon(selectedIcons[i]),
                    label: labels[i],
                  ),
              ],
            ),
          );
        }

        final extended = width >= kNavExpandedMinWidth;
        return Scaffold(
          body: Row(
            children: [
              NavigationRail(
                selectedIndex: selectedIndex,
                onDestinationSelected: onSelected,
                // Extended labels are mutually exclusive with labelType per
                // NavigationRail's assertions.
                extended: extended,
                labelType: extended ? null : NavigationRailLabelType.selected,
                destinations: <NavigationRailDestination>[
                  for (var i = 0; i < labels.length; i++)
                    NavigationRailDestination(
                      icon: Icon(icons[i]),
                      selectedIcon: Icon(selectedIcons[i]),
                      label: Text(labels[i]),
                    ),
                ],
              ),
              const VerticalDivider(width: 1, thickness: 1),
              Expanded(child: child),
            ],
          ),
        );
      },
    );
  }

  int _selectedIndexFor(String matchedLocation) {
    if (matchedLocation.startsWith(routeContainers)) return 1;
    if (matchedLocation.startsWith(routeServers)) return 2;
    return 0;
  }

  void _go(BuildContext context, int index) {
    switch (index) {
      case 0:
        context.go(routeDashboard);
      case 1:
        context.go(routeContainers);
      case 2:
        context.go(routeServers);
    }
  }
}
