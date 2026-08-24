import 'package:connectivity_plus/connectivity_plus.dart';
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

/// True when the reported interfaces carry no usable connection.
bool isOffline(List<ConnectivityResult> results) =>
    results.isEmpty || results.every((r) => r == ConnectivityResult.none);

/// Connectivity changes; offline is an empty list or only `none` entries.
///
/// The underlying stream does not replay the current state on subscribe,
/// so consumers treat loading as online until the first event arrives.
@riverpod
Stream<List<ConnectivityResult>> connectivityStatus(Ref ref) {
  return Connectivity().onConnectivityChanged;
}

/// Last successful snapshot, kept alive across provider rebuilds so a
/// failed refresh degrades to cached data instead of wiping the grid.
class SnapshotCache {
  Snapshot? latest;
}

@Riverpod(keepAlive: true)
SnapshotCache snapshotCache(Ref ref) => SnapshotCache();

/// Snapshot payload plus a staleness flag for offline resilience.
class SnapshotView {
  const SnapshotView({required this.snapshot, this.isStale = false});

  final Snapshot snapshot;

  /// True when [snapshot] came from the cache after a failed refresh.
  final bool isStale;
}

/// Dashboard snapshot with stale-data fallback.
///
/// On fetch failure the previous good snapshot stays visible and is
/// flagged stale (rendered as a timestamp chip); only a cold failure
/// with no cache propagates as an error.
@riverpod
Future<SnapshotView> snapshot(Ref ref) async {
  final cache = ref.watch(snapshotCacheProvider);
  try {
    final snap = await ref.watch(apiClientProvider).snapshot();
    cache.latest = snap;
    return SnapshotView(snapshot: snap);
  } catch (error, stackTrace) {
    final cached = cache.latest;
    if (cached != null) {
      return SnapshotView(snapshot: cached, isStale: true);
    }
    Error.throwWithStackTrace(error, stackTrace);
  }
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
  final service = PollingAlertService(ref.watch(apiClientProvider));
  ref.onDispose(service.stop);
  return service;
}
