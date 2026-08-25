import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:lazypod_mobile/core/auth/auth_state.dart';
import 'package:lazypod_mobile/core/auth/token_store.dart';
import 'package:lazypod_mobile/core/router/app_router.dart';
import 'package:lazypod_mobile/core/router/nav_shell.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';

/// Placeholder routed content so shell tests avoid network-backed
/// feature providers while still exercising real routing.
class _StubScreen extends StatelessWidget {
  const _StubScreen(this.tag);

  final String tag;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(tag)),
      body: Center(child: Text('$tag BODY', key: Key('${tag}_BODY'))),
    );
  }
}

GoRouter _stubRouter() {
  return GoRouter(
    initialLocation: routeDashboard,
    routes: [
      ShellRoute(
        builder: (context, state, child) => NavShell(child: child),
        routes: [
          GoRoute(
            path: routeDashboard,
            builder: (_, _) => const _StubScreen('DASHBOARD'),
          ),
          GoRoute(
            path: routeContainers,
            builder: (_, _) => const _StubScreen('CONTAINERS'),
          ),
          GoRoute(
            path: routeServers,
            builder: (_, _) => const _StubScreen('SERVERS'),
          ),
        ],
      ),
      // Outside the shell: pushed full-screen above it.
      GoRoute(
        path: '/containers/:id',
        builder: (_, _) => const _StubScreen('DETAIL'),
      ),
      GoRoute(
        path: '/containers/:id/logs',
        builder: (_, _) => const _StubScreen('LOGS'),
      ),
    ],
  );
}

/// Pumps [NavShell] through a real go_router at the given logical size
/// (devicePixelRatio 1.0 keeps physical == logical dp).
Future<GoRouter> _pumpShell(WidgetTester tester, Size logicalSize) async {
  tester.view.physicalSize = logicalSize;
  tester.view.devicePixelRatio = 1.0;
  addTearDown(tester.view.resetPhysicalSize);
  addTearDown(tester.view.resetDevicePixelRatio);

  final router = _stubRouter();
  await tester.pumpWidget(
    MaterialApp.router(
      localizationsDelegates: const [
        AppLocalizations.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
      ],
      supportedLocales: AppLocalizations.supportedLocales,
      routerConfig: router,
    ),
  );
  await tester.pumpAndSettle();
  return router;
}

Finder _barDestination(String label) => find.descendant(
      of: find.byType(NavigationBar),
      matching: find.text(label),
    );

Finder _railDestination(String label) => find.descendant(
      of: find.byType(NavigationRail),
      matching: find.text(label),
    );

void main() {
  testWidgets('compact width renders bottom NavigationBar without rail',
      (tester) async {
    await _pumpShell(tester, const Size(400, 800)); // Compact < 600dp.

    expect(find.byType(NavigationBar), findsOneWidget);
    expect(find.byType(NavigationRail), findsNothing);
    // Same three destinations across breakpoints.
    expect(_barDestination('Dashboard'), findsOneWidget);
    expect(_barDestination('Containers'), findsOneWidget);
    expect(_barDestination('Servers'), findsOneWidget);
    expect(find.text('DASHBOARD BODY'), findsOneWidget);
  });

  testWidgets('medium width renders collapsed NavigationRail',
      (tester) async {
    await _pumpShell(tester, const Size(700, 1000)); // Medium 600-840dp.

    expect(find.byType(NavigationRail), findsOneWidget);
    expect(find.byType(NavigationBar), findsNothing);
    final rail = tester.widget<NavigationRail>(find.byType(NavigationRail));
    expect(rail.extended, isFalse); // Labels extend only at >= 840dp.
    expect(find.text('DASHBOARD BODY'), findsOneWidget);
  });

  testWidgets('expanded width renders NavigationRail with extended labels',
      (tester) async {
    await _pumpShell(tester, const Size(1200, 900)); // Expanded >= 840dp.

    expect(find.byType(NavigationRail), findsOneWidget);
    expect(find.byType(NavigationBar), findsNothing);
    final rail = tester.widget<NavigationRail>(find.byType(NavigationRail));
    expect(rail.extended, isTrue);
    // Extended rails render every destination label inline, not just the
    // selected one.
    expect(_railDestination('Dashboard'), findsOneWidget);
    expect(_railDestination('Containers'), findsOneWidget);
    expect(_railDestination('Servers'), findsOneWidget);
    expect(find.text('DASHBOARD BODY'), findsOneWidget);
  });

  testWidgets('tapping NavigationBar destinations switches routed child',
      (tester) async {
    await _pumpShell(tester, const Size(400, 800));

    await tester.tap(_barDestination('Containers'));
    await tester.pumpAndSettle();
    expect(find.text('CONTAINERS BODY'), findsOneWidget);
    expect(
      tester.widget<NavigationBar>(find.byType(NavigationBar)).selectedIndex,
      1,
    );

    await tester.tap(_barDestination('Servers'));
    await tester.pumpAndSettle();
    expect(find.text('SERVERS BODY'), findsOneWidget);
    expect(
      tester.widget<NavigationBar>(find.byType(NavigationBar)).selectedIndex,
      2,
    );

    await tester.tap(_barDestination('Dashboard'));
    await tester.pumpAndSettle();
    expect(find.text('DASHBOARD BODY'), findsOneWidget);
    expect(
      tester.widget<NavigationBar>(find.byType(NavigationBar)).selectedIndex,
      0,
    );
  });

  testWidgets('tapping NavigationRail destinations switches routed child',
      (tester) async {
    await _pumpShell(tester, const Size(1200, 900));

    await tester.tap(_railDestination('Servers'));
    await tester.pumpAndSettle();
    expect(find.text('SERVERS BODY'), findsOneWidget);
    expect(
      tester.widget<NavigationRail>(find.byType(NavigationRail)).selectedIndex,
      2,
    );

    await tester.tap(_railDestination('Containers'));
    await tester.pumpAndSettle();
    expect(find.text('CONTAINERS BODY'), findsOneWidget);
    expect(
      tester.widget<NavigationRail>(find.byType(NavigationRail)).selectedIndex,
      1,
    );
  });

  testWidgets('detail route renders full-screen above the shell',
      (tester) async {
    final router = await _pumpShell(tester, const Size(400, 800));

    router.push('/containers/c1');
    await tester.pumpAndSettle();

    // No shell chrome on pushed detail/log routes.
    expect(find.text('DETAIL BODY'), findsOneWidget);
    expect(find.byType(NavigationBar), findsNothing);
    expect(find.byType(NavigationRail), findsNothing);

    router.pop();
    await tester.pumpAndSettle();

    // Shell chrome returns once the full-screen route is dismissed.
    expect(find.text('DASHBOARD BODY'), findsOneWidget);
    expect(find.byType(NavigationBar), findsOneWidget);
  });

  test('buildAppRouter wraps destinations in shell, detail/log routes outside',
      () {
    final router = buildAppRouter(AuthState(MemoryTokenStore()));

    final shellPaths = <String>{};
    var shellCount = 0;
    final barePaths = <String>{};

    void walk(RouteBase route) {
      if (route is ShellRoute) {
        shellCount++;
        for (final child in route.routes) {
          if (child is GoRoute) shellPaths.add(child.path);
        }
        return;
      }
      if (route is GoRoute) {
        barePaths.add(route.path);
        for (final child in route.routes) {
          walk(child);
        }
      }
    }

    for (final route in router.configuration.routes) {
      walk(route);
    }

    // Exactly one shell hosts the three primary destinations.
    expect(shellCount, 1);
    expect(shellPaths, {routeDashboard, routeContainers, routeServers});
    // Detail and log routes must live outside the shell so they push
    // full-screen above it.
    expect(barePaths, containsAll(['/containers/:id', '/containers/:id/logs']));
    expect(
      barePaths.intersection(shellPaths),
      isEmpty,
      reason: 'detail/log routes must not render inside NavShell',
    );
  });
}
