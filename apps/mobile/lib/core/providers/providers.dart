import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../../core/api/api_client.dart';
import '../../core/alerts/polling_alert_service.dart';
import '../../core/auth/auth_state.dart';
import '../../core/models/models.dart';

part 'providers.g.dart';

/// Overridden with the eagerly-loaded instance in main(); never built here.
@Riverpod(keepAlive: true)
AuthState authState(Ref ref) {
  throw UnimplementedError('authStateProvider is overridden in main()');
}

/// Keep-alive API client bound to the current AuthState.
@Riverpod(keepAlive: true)
ApiClient apiClient(Ref ref) {
  return ref.watch(authStateProvider).buildClient();
}

@Riverpod(keepAlive: true)
Future<ServerVersion> serverVersion(Ref ref) {
  return ref.watch(apiClientProvider).version();
}

@riverpod
Future<Snapshot> snapshot(Ref ref) {
  return ref.watch(apiClientProvider).snapshot();
}

@riverpod
Future<LogPage> containerLogs(
  Ref ref,
  String containerId, {
  String? engine,
  int tail = 200,
}) {
  return ref.watch(apiClientProvider).logs(containerId, engine: engine, tail: tail);
}

@riverpod
Future<InspectResult> containerInspect(
  Ref ref,
  String containerId, {
  String? engine,
}) {
  return ref.watch(apiClientProvider).inspect(containerId, engine: engine);
}

/// Foreground container-death alerting; started/stopped with pairing.
@riverpod
PollingAlertService pollingAlertService(Ref ref) {
  final service = PollingAlertService(client: ref.watch(apiClientProvider));
  ref.onDispose(service.stop);
  return service;
}
