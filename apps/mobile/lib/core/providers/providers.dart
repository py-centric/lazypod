import 'dart:async';

import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../api/api_client.dart';
import '../alerts/polling_alert_service.dart';
import '../auth/auth_state.dart';
import '../models/models.dart';
import '../ws/stream_socket.dart';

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

/// Fan-out point for authoritative snapshots arriving over the live
/// /api/v1/events stream.
///
/// The connection controller publishes every order-checked [SnapshotFrame]
/// payload here; the dashboard provider subscribes, so live replaces land
/// in exactly the same provider the REST cold start feeds. Kept alive so
/// frames published while no screen watches the dashboard still reach the
/// containers pager and caches.
class SnapshotFrameBus {
  final _controller = StreamController<Snapshot>.broadcast();

  /// Latest frames, newest applied last (ordering is enforced upstream).
  Stream<Snapshot> get stream => _controller.stream;

  /// Publishes one authoritative full-replace payload.
  void publish(Snapshot snap) {
    if (!_controller.isClosed) _controller.add(snap);
  }

  Future<void> close() => _controller.close();
}

@Riverpod(keepAlive: true)
SnapshotFrameBus snapshotFrameBus(Ref ref) {
  final bus = SnapshotFrameBus();
  ref.onDispose(bus.close);
  return bus;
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

/// Dashboard snapshot with stale-data fallback plus live WebSocket ingest.
///
/// Emission sequence:
/// 1. Cold start over REST (GET /api/v1/snapshot). On fetch failure the
///    previous good snapshot stays visible and is flagged stale (rendered
///    as a timestamp chip); only a cold failure with no cache propagates
///    as an error.
/// 2. Live tail: every frame on the [snapshotFrameBus] is yielded as an
///    authoritative full-replace with no REST round-trip. Frames are
///    order-guarded upstream ([StreamSocket]), so delayed redelivery
///    never regresses the grid.
///
/// Invalidation (pull-to-refresh, resume healing) restarts the sequence
/// and therefore performs exactly one fresh REST fetch.
@riverpod
Stream<SnapshotView> snapshot(Ref ref) async* {
  final cache = ref.watch(snapshotCacheProvider);
  final bus = ref.watch(snapshotFrameBusProvider);
  try {
    final snap = await ref.watch(apiClientProvider).snapshot();
    cache.latest = snap;
    yield SnapshotView(snapshot: snap);
  } catch (error, stackTrace) {
    final cached = cache.latest;
    if (cached == null) {
      Error.throwWithStackTrace(error, stackTrace);
    }
    yield SnapshotView(snapshot: cached, isStale: true);
  }
  await for (final snap in bus.stream) {
    cache.latest = snap;
    yield SnapshotView(snapshot: snap);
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
