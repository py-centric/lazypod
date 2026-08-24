/// Reconnecting WebSocket client scaffold for live container streams.
///
/// Status: STUB. The axum server currently exposes REST only; this module
/// ships now so screens (log follow, dashboard live counts) can adopt it
/// without restructuring later.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:math';

/// Base delay for the first reconnect attempt.
const Duration kReconnectBaseDelay = Duration(milliseconds: 500);

/// Upper bound for any single reconnect delay.
const Duration kReconnectMaxDelay = Duration(seconds: 30);

/// Watchdog window: if no frame arrives within this period the socket is
/// considered stale and will be recycled.
const Duration kWatchdogInterval = Duration(seconds: 15);

enum StreamSocketState { idle, connecting, open, backingOff, closed }

/// Exponential backoff with full jitter:
///
///   delay(attempt) = random(0 .. min(max, base * 2^attempt))
///
/// - attempt 0 caps at 500 ms, attempt 1 at 1 s, attempt 2 at 2 s, ...
/// - everything from attempt 7 onward caps at 30 s.
/// - full jitter spreads each attempt uniformly across its cap to avoid
///   thundering-herd reconnects after a server restart.
Duration backoffDelay(
  int attempt, {
  Random? random,
  Duration base = kReconnectBaseDelay,
  Duration max = kReconnectMaxDelay,
}) {
  assert(attempt >= 0, 'attempt must be non-negative');
  final rng = random ?? Random();
  final exponentialMs = base.inMilliseconds * pow(2.0, attempt).toDouble();
  final capMs = min(exponentialMs.toDouble(), max.inMilliseconds.toDouble());
  final jittered = rng.nextDouble() * capMs;
  return Duration(milliseconds: jittered.round());
}

/// TODO(streaming): wire to a server WS endpoint once one exists. Until then
/// nothing in the app constructs this class; connect/close/backoff/watchdog
/// supervision is scaffolded and unit-tested at the backoff level.
class StreamSocket {
  StreamSocket({required this.readToken, this.random});

  final Future<String?> Function() readToken;
  final Random? random;

  final _messages = StreamController<String>.broadcast();
  Timer? _watchdogTimer;
  Timer? _reconnectTimer;
  Uri? _currentUri;
  DateTime _lastFrameAt = DateTime.now();
  int _attempt = 0;
  bool _closedByUser = false;

  StreamSocketState state = StreamSocketState.idle;

  /// Broadcast stream of decoded text frames.
  Stream<String> get messages => _messages.stream;

  /// Opens the socket and installs reconnect/watchdog supervision.
  ///
  /// TODO(auth): decide transport for the bearer token. Native sockets can
  /// send an Authorization header; browsers cannot, so a short-lived query
  /// ticket may be required if web targets are ever built.
  Future<void> connect(Uri uri) async {
    _closedByUser = false;
    _attempt = 0;
    state = StreamSocketState.connecting;
    await _open(uri);
    // Connection establishment counts as the first liveness epoch; frames
    // refresh this timestamp once wired.
    _lastFrameAt = DateTime.now();
    _startWatchdog();
  }

  Future<void> _open(Uri uri) async {
    _currentUri = uri;
    final token = await readToken();
    // TODO(impl): swap in IOWebSocketChannel.connect(uri, headers: ...) once
    // the server exposes a WS endpoint; forward frames into _messages and
    // stamp liveness on every message.
    assert(uri.isScheme('ws') || uri.isScheme('wss'));
    assert(token == null || token.isNotEmpty);
  }

  void _startWatchdog() {
    _watchdogTimer?.cancel();
    _watchdogTimer = Timer.periodic(kWatchdogInterval, (_) {
      final silentFor = DateTime.now().difference(_lastFrameAt);
      if (silentFor > kWatchdogInterval && _currentUri != null) {
        // Stale connection: tear down and let backoff scheduling recover.
        // TODO(impl): close with policy code 4000 before scheduling.
        _scheduleReconnect(_currentUri!);
      }
    });
  }

  void _scheduleReconnect(Uri uri) {
    if (_closedByUser) return;
    state = StreamSocketState.backingOff;
    final delay = backoffDelay(_attempt, random: random);
    _attempt += 1;
    _reconnectTimer?.cancel();
    _reconnectTimer = Timer(delay, () => _open(uri));
  }

  /// Closes the socket and cancels all supervision timers.
  Future<void> close() async {
    _closedByUser = true;
    _watchdogTimer?.cancel();
    _watchdogTimer = null;
    _reconnectTimer?.cancel();
    _reconnectTimer = null;
    state = StreamSocketState.closed;
    // TODO(impl): gracefully close the underlying channel sink here.
    await _messages.close();
  }
}

/// Convenience encoder for frames until a real protocol lands.
String encodeFrame(Map<String, Object?> payload) => jsonEncode(payload);
