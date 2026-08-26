/// Live event-stream client for GET /api/v1/events (ADR-0004).
///
/// Wire contract (mirrors crates/lazypod-server/src/routes/ws.rs):
/// - The paired base URI upgrades its scheme to websocket (http -> ws,
///   https -> wss) and joins the `/api/v1/events` path. The bearer token
///   rides in the Authorization header of the upgrade handshake itself.
/// - Every frame is a text frame shaped like
///   `{"type":"snapshot","generated_at":...,"data":...}` where the stamp
///   is an RFC 3339 instant and `data` carries the full REST-shaped
///   inventory: running, stopped, images, volumes, networks, pods and
///   partial_errors collections. The first frame arrives immediately
///   after the handshake as an authoritative full-replace; later frames
///   are pushed on change only (the server dedups unchanged inventory),
///   which makes silence a healthy steady state rather than a stalled
///   connection.
/// - The server sends protocol pings every 20 seconds and closes slow
///   consumers with close code 1013. Both cases recover through exactly
///   the same backoff path as any other disconnect: nothing special is
///   required beyond reconnecting normally.
library;

import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:web_socket_channel/io.dart';
import 'package:web_socket_channel/web_socket_channel.dart';

import '../api/api_client.dart' show kAuthorizationHeader;
import '../models/models.dart';

/// Base delay for the first reconnect attempt.
const Duration kReconnectBaseDelay = Duration(milliseconds: 500);

/// Upper bound for any single reconnect delay.
const Duration kReconnectMaxDelay = Duration(seconds: 30);

/// Watchdog window applied to the bootstrap phase of a connection.
///
/// The contract guarantees a snapshot immediately after the handshake, so
/// a silent window this long means the stream never came up and must be
/// recycled. Once the first frame lands the watchdog disarms for good:
/// under change-only delivery an idle socket is healthy, and liveness
/// detection continues at the transport layer via [kPingInterval].
const Duration kWatchdogInterval = Duration(seconds: 15);

/// Client-side protocol ping cadence, mirroring the server's 20 second
/// keepalive. Half-open sockets therefore fail within at most two ping
/// periods and surface as ordinary stream errors feeding the backoff
/// ladder below.
const Duration kPingInterval = Duration(seconds: 20);

/// Path joined onto the paired server base URI for the event stream.
const String kEventsPath = '/api/v1/events';

/// `type` discriminator carried by every snapshot frame.
const String kSnapshotFrameType = 'snapshot';

/// Supervision states exposed by [StreamSocket.states].
enum StreamSocketState { idle, connecting, open, backingOff, closed }

/// One authoritative inventory replace delivered by the stream.
class SnapshotFrame {
  const SnapshotFrame({
    required this.type,
    required this.generatedAt,
    required this.snapshot,
  });

  /// Frame discriminator; always [kSnapshotFrameType] for valid frames.
  final String type;

  /// Server-side generation stamp used for ordering (RFC 3339).
  final DateTime? generatedAt;

  /// Full inventory payload, parsed identically to REST /api/v1/snapshot.
  final Snapshot snapshot;

  @override
  String toString() => 'SnapshotFrame(type: $type, generatedAt: $generatedAt)';
}

/// Parses one inbound message into a [SnapshotFrame].
///
/// Returns null for anything that is not a well-formed snapshot frame
/// (binary payloads, invalid JSON, missing or foreign `type`, missing or
/// non-object `data`): malformed input is skipped, never thrown, so a
/// chatty or buggy peer cannot crash the client.
SnapshotFrame? parseSnapshotFrame(Object? message) {
  if (message is! String) return null;
  final Object? decoded;
  try {
    decoded = const JsonDecoder().convert(message);
  } on FormatException {
    return null;
  }
  if (decoded is! Map<String, dynamic>) return null;
  if ((decoded['type'] ?? '').toString() != kSnapshotFrameType) return null;
  final data = decoded['data'];
  if (data is! Map<String, dynamic>) return null;
  return SnapshotFrame(
    type: kSnapshotFrameType,
    generatedAt: decoded['generated_at'] == null
        ? null
        : DateTime.tryParse(decoded['generated_at'].toString()),
    snapshot: Snapshot.fromJson(data),
  );
}

/// Upgrades a paired http(s) base URI into the ws(s) events endpoint.
Uri eventsUriFromBase(Uri base) {
  final secure = base.scheme == 'https' || base.scheme == 'wss';
  final basePath = base.path.endsWith('/')
      ? base.path.substring(0, base.path.length - 1)
      : base.path;
  return base.replace(
    scheme: secure ? 'wss' : 'ws',
    path: '$basePath$kEventsPath',
  );
}

/// Creates the underlying channel; injectable so tests can drive the
/// socket against an in-memory fake server.
typedef WebSocketChannelFactory = WebSocketChannel Function(
  Uri uri,
  Map<String, String> headers,
);

WebSocketChannel _defaultChannel(Uri uri, Map<String, String> headers) {
  return IOWebSocketChannel.connect(
    uri,
    headers: headers,
    pingInterval: kPingInterval,
  );
}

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

/// Reconnecting WebSocket client for the live snapshot stream.
///
/// Supervision integrated on top of the raw channel:
/// - backoff + full jitter between attempts ([backoffDelay]);
/// - a bootstrap watchdog: no first frame within [kWatchdogInterval]
///   recycles the connection (see the constant's documentation);
/// - transport liveness via client pings ([kPingInterval]);
/// - stale-frame suppression: frames whose `generated_at` is not newer
///   than the previously applied one are dropped before emission, so a
///   delayed redelivery can never overwrite newer inventory.
class StreamSocket {
  StreamSocket({
    required this.readToken,
    this.random,
    WebSocketChannelFactory? channelFactory,
    DateTime Function()? now,
  })  : channelFactory = channelFactory ?? _defaultChannel,
        _now = now ?? DateTime.now;

  /// Resolves the bearer token sent in the handshake Authorization header.
  final Future<String?> Function() readToken;

  /// Jitter source for the reconnect ladder; deterministic in tests.
  final Random? random;

  /// Channel builder, overridable with a stub server implementation.
  final WebSocketChannelFactory channelFactory;

  /// Wall clock, injectable so tests can simulate watchdog expiry.
  final DateTime Function() _now;

  final _frames = StreamController<SnapshotFrame>.broadcast();
  final _states = StreamController<StreamSocketState>.broadcast();

  WebSocketChannel? _channel;
  Timer? _watchdogTimer;
  Timer? _reconnectTimer;
  Uri? _baseUri;
  DateTime? _connectedAt;
  bool _receivedAnyFrame = false;
  DateTime? _lastGeneratedAt;
  int _attempt = 0;
  bool _closedByUser = false;

  StreamSocketState _state = StreamSocketState.idle;

  /// Current supervision state.
  StreamSocketState get state => _state;

  /// Close code reported by the last server-initiated termination, when
  /// known (1013 marks the slow-consumer case; it reconnects like any
  /// other closure).
  int? get lastCloseCode => _lastCloseCode;
  int? _lastCloseCode;

  /// Broadcast stream of parsed, order-checked snapshot frames.
  Stream<SnapshotFrame> get frames => _frames.stream;

  /// Broadcast stream of supervision state transitions.
  Stream<StreamSocketState> get states => _states.stream;

  void _setState(StreamSocketState value) {
    if (_state == value) return;
    _state = value;
    if (!_states.isClosed) _states.add(value);
  }

  /// Opens the stream against a paired server base URI and installs
  /// reconnect/watchdog supervision.
  ///
  /// Idempotent while running: call [close] first to change target.
  Future<void> connect(Uri baseUri) async {
    _closedByUser = false;
    _lastCloseCode = null;
    _baseUri = baseUri;
    await _open();
  }

  Future<void> _open() async {
    final base = _baseUri;
    if (base == null || _closedByUser) return;
    _cancelReconnect();
    _cancelWatchdog();
    _setState(StreamSocketState.connecting);

    final token = await readToken();
    assert(token == null || token.isNotEmpty, 'paired tokens are non-empty');
    final headers = <String, String>{
      if (token != null && token.isNotEmpty)
        kAuthorizationHeader: 'Bearer $token',
    };

    final WebSocketChannel channel;
    try {
      channel = channelFactory(eventsUriFromBase(base), headers);
    } catch (_) {
      // Factory failure behaves like any dropped handshake.
      _handleLoss(null);
      return;
    }
    _channel = channel;
    _connectedAt = _now();
    _receivedAnyFrame = false;

    unawaited(
      channel.ready.then<void>((_) {
        if (!identical(_channel, channel)) return;
        // A completed handshake restarts the backoff ladder.
        _attempt = 0;
        _armBootstrapWatchdog();
        _setState(StreamSocketState.open);
      }).catchError((Object _) {
        if (identical(_channel, channel)) _handleLoss(channel.closeCode);
      }),
    );

    channel.stream.listen(
      _onMessage,
      onError: (Object _) {
        if (identical(_channel, channel)) _handleLoss(channel.closeCode);
      },
      onDone: () {
        if (identical(_channel, channel)) _handleLoss(channel.closeCode);
      },
      cancelOnError: true,
    );
  }

  void _onMessage(Object? data) {
    _receivedAnyFrame = true;
    _cancelWatchdog();
    final frame = parseSnapshotFrame(data);
    if (frame == null) return; // malformed frames are ignored entirely

    final stamp = frame.generatedAt;
    final applied = _lastGeneratedAt;
    // Ordering guard: drop anything not strictly newer than the last
    // applied frame so delayed redelivery cannot regress the UI.
    if (stamp != null && applied != null && !stamp.isAfter(applied)) return;
    _lastGeneratedAt = stamp ?? applied;

    if (!_frames.isClosed) _frames.add(frame);
  }

  void _armBootstrapWatchdog() {
    _watchdogTimer?.cancel();
    _watchdogTimer = Timer.periodic(kWatchdogInterval, (_) {
      final connectedAt = _connectedAt;
      if (_receivedAnyFrame || connectedAt == null || _closedByUser) return;
      // Contract breach: the opening snapshot never arrived. Recycle the
      // wedged connection through the normal backoff path.
      if (_now().difference(connectedAt) > kWatchdogInterval) {
        _handleLoss(null);
      }
    });
  }

  /// Tears the current channel down and schedules a backoff reconnect.
  ///
  /// Slow-consumer closes (1013) intentionally take the same road as any
  /// other termination: reconnect normally.
  void _handleLoss(int? closeCode) {
    if (_closedByUser) return;
    if (_state == StreamSocketState.backingOff ||
        _state == StreamSocketState.closed) {
      return; // loss already handled for this epoch
    }
    _lastCloseCode = closeCode;
    _teardownChannel();
    _scheduleReconnect();
  }

  Future<void> _teardownChannel() async {
    _cancelWatchdog();
    final channel = _channel;
    _channel = null;
    if (channel != null) {
      try {
        await channel.sink.close();
      } catch (_) {
        // The transport may already be dead; supervision continues.
      }
    }
  }

  void _scheduleReconnect() {
    if (_closedByUser || _baseUri == null) return;
    _setState(StreamSocketState.backingOff);
    final delay = backoffDelay(_attempt, random: random);
    _attempt += 1;
    _reconnectTimer?.cancel();
    _reconnectTimer = Timer(delay, () => unawaited(_open()));
  }

  void _cancelWatchdog() {
    _watchdogTimer?.cancel();
    _watchdogTimer = null;
  }

  void _cancelReconnect() {
    _reconnectTimer?.cancel();
    _reconnectTimer = null;
  }

  /// Closes the socket and cancels all supervision timers.
  ///
  /// Safe to call from any state, multiple times.
  Future<void> close() async {
    _closedByUser = true;
    _cancelWatchdog();
    _cancelReconnect();
    await _teardownChannel();
    _setState(StreamSocketState.closed);
    if (!_frames.isClosed) await _frames.close();
    if (!_states.isClosed) await _states.close();
  }
}

/// Convenience encoder for outbound frames (client-to-server traffic is
/// currently receive-only; kept for wire-level tests).
String encodeFrame(Map<String, Object?> payload) => jsonEncode(payload);
