import 'package:flutter/material.dart';
import 'package:go_router/go_router.dart';

import '../../features/containers/container_detail_screen.dart';
import '../../features/containers/containers_screen.dart';
import '../../features/dashboard/dashboard_screen.dart';
import '../../features/logs/log_viewer_screen.dart';
import '../../features/pairing/pairing_screen.dart';
import '../../features/servers/settings_screen.dart';
import '../auth/auth_state.dart';
import '../models/models.dart';
import 'nav_shell.dart';

/// Canonical route paths.
const String routePairing = '/pairing';
const String routeDashboard = '/dashboard';
const String routeContainers = '/containers';
const String routeServers = '/servers';

/// Builds the application router.
///
/// Redirect policy: without stored credentials every route lands on
/// /pairing; once paired, /pairing bounces to /dashboard. [auth] doubles as
/// the refreshListenable so redirects re-evaluate after pair/logout.
GoRouter buildAppRouter(AuthState auth) {
  return GoRouter(
    initialLocation: auth.isPaired ? routeDashboard : routePairing,
    refreshListenable: auth,
    redirect: (context, state) {
      final paired = auth.isPaired;
      final location = state.matchedLocation;
      if (!paired && location != routePairing) return routePairing;
      if (paired && location == routePairing) return routeDashboard;
      return null;
    },
    routes: [
      GoRoute(
        path: '/',
        redirect: (context, state) =>
            auth.isPaired ? routeDashboard : routePairing,
      ),
      GoRoute(
        path: routePairing,
        builder: (context, state) => PairingScreen(auth: auth),
      ),
      // Adaptive navigation shell (constitution mandate): top-level
      // destinations render inside NavShell so the NavigationBar/Rail stays
      // visible across dashboard, containers and servers.
      ShellRoute(
        builder: (context, state, child) => NavShell(child: child),
        routes: [
          GoRoute(
            path: routeDashboard,
            builder: (context, state) => const DashboardScreen(),
          ),
          GoRoute(
            path: routeContainers,
            builder: (context, state) => const ContainersScreen(),
          ),
          GoRoute(
            path: routeServers,
            builder: (context, state) => const SettingsScreen(),
          ),
        ],
      ),
      // Detail and log routes stay outside the shell: pushed full-screen
      // above it by go_router.
      GoRoute(
        path: '/containers/:id',
        builder: (context, state) {
          final extra = state.extra;
          return ContainerDetailScreen(
            containerId: state.pathParameters['id']!,
            initialContainer:
                extra is ContainerInfo ? extra : null,
          );
        },
      ),
      GoRoute(
        path: '/containers/:id/logs',
        builder: (context, state) => LogViewerScreen(
          containerId: state.pathParameters['id']!,
          engine: state.uri.queryParameters['engine'],
          containerName: state.uri.queryParameters['name'],
        ),
      ),
    ],
  );
}

/// Convenience helper used by the detail screen to open the log viewer.
void openLogs(
  BuildContext context, {
  required String id,
  required String name,
  String? engine,
}) {
  final query = Uri(
    queryParameters: <String, String>{
      'name': name,
      if (engine != null && engine.isNotEmpty) 'engine': engine,
    },
  ).query;
  context.push('/containers/${Uri.encodeComponent(id)}/logs'
      '${query.isEmpty ? '' : '?$query'}');
}
