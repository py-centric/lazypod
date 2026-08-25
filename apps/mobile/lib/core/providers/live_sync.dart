import 'dart:async';

import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../auth/auth_state.dart';
import '../ws/stream_socket.dart';
import 'containers_pager.dart';
import 'providers.dart';

part 'live_sync.g.dart';

/// Coarse live-stream health surfaced by the connection banner.
enum LiveConnectionStatus {
  /// No stream requested (unpaired, backgrounded or stopped).
  idle,

  /// Handshake or reconnect in flight; cached data is shown.
  connecting,

  /// Socket open: dashboard data tracks the server live.
  live,

  /// Socket lost and backoff scheduled; cached data is shown.
  reconnecting,
}

/// Owns the /api/v1/events socket and routes its frames into the same
/// providers the REST cold-start path feeds.
///
/// Lifecycle contract:
/// - [start]: open the stream once credentials are paired (idempotent).
/// - [pause]: app backgrounded: close the socket cleanly, keep caches.
/// - [resume]: app foregrounded again: ensure connected plus exactly one
///   REST refetch to heal any gap accumulated while suspended.
/// - [stop]: credentials gone (logout); fully tear down.
///
/// Frames carry a `generated_at` stamp and are order-guarded inside
/// [StreamSocket], so stale redelivery never regresses the UI here.
@Riverpod(keepAlive: true)
class ConnectionController extends _$ConnectionController {
  /// Socket builder, overridable in tests with a stub-backed socket.
  StreamSocket Function()? socketFactory;

  StreamSocket? _socket;
  StreamSubscription<SnapshotFrame>? _framesSub;
  StreamSubscription<StreamSocketState>? _statesSub;

  bool get _isRunning => _socket != null;

  @override
  LiveConnectionStatus build() => LiveConnectionStatus.idle;

  AuthState get _auth => ref.read(authStateProvider);

  /// Opens the event stream when paired; no-op when already running or
  /// when no credentials are stored yet.
  Future<void> start() async {
    if (_isRunning) return;
    final auth = _auth;
    if (!auth.isPaired) return;
    final socket =
        socketFactory?.call() ?? StreamSocket(readToken: () async => auth.token);
    _socket = socket;
    // Subscribe before connect so no early transition is missed.
    _statesSub = socket.states.listen(_onSocketState);
    _framesSub = socket.frames.listen(_applyFrame);
    state = LiveConnectionStatus.connecting;
    await socket.connect(auth.baseUri);
  }

  /// App paused: close the socket cleanly and release subscriptions.
  ///
  /// Cached provider state is deliberately left untouched so the next
  /// foreground frame renders instantly.
  Future<void> pause() async {
    final socket = _socket;
    if (socket == null) return;
    _socket = null;
    await _cancelSubscriptions();
    await socket.close();
    state = LiveConnectionStatus.idle;
  }

  /// App resumed (or pairing completed): make sure the stream runs and
  /// heal any background gap with one REST refetch of both sources.
  Future<void> resume() async {
    final auth = _auth;
    if (!auth.isPaired) return;
    if (!_isRunning) await start();
    // One REST refetch on resume; later updates ride the stream only.
    ref.invalidate(snapshotProvider);
    await ref.read(containersPagerProvider.notifier).refresh();
  }

  /// Credentials removed: full teardown regardless of current state.
  Future<void> stop() async {
    _socket = null;
    await _cancelSubscriptions();
    state = LiveConnectionStatus.idle;
  }

  Future<void> _cancelSubscriptions() async {
    await _framesSub?.cancel();
    await _statesSub?.cancel();
    _framesSub = null;
    _statesSub = null;
  }

  void _onSocketState(StreamSocketState socketState) {
    switch (socketState) {
      case StreamSocketState.open:
        state = LiveConnectionStatus.live;
      case StreamSocketState.backingOff:
        state = LiveConnectionStatus.reconnecting;
      case StreamSocketState.connecting:
        state = LiveConnectionStatus.connecting;
      case StreamSocketState.idle:
      case StreamSocketState.closed:
        // Terminal/idle socket states do not change what the user sees:
        // pause() owns the transition back to idle.
        break;
    }
  }

  /// Routes one authoritative frame into the shared providers.
  ///
  /// The dashboard provider subscribes to the frame bus, so publishing
  /// updates exactly the state the REST cold start feeds without any
  /// HTTP request. The containers pager is refreshed only when someone
  /// is actually watching it (ref.exists), which keeps frames arriving
  /// before the list screen is ever opened from triggering a REST cold
  /// start as a side effect.
  void _applyFrame(SnapshotFrame frame) {
    ref.read(snapshotFrameBusProvider).publish(frame.snapshot);
    if (ref.exists(containersPagerProvider)) {
      ref
          .read(containersPagerProvider.notifier)
          .applyLiveInventory(frame.snapshot);
    }
  }
}
