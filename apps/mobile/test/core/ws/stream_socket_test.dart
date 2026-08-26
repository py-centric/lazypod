import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/ws/stream_socket.dart';
import 'package:stream_channel/stream_channel.dart';
import 'package:web_socket_channel/web_socket_channel.dart';

/// Deterministic jitter source: every draw returns [value].
class _ForcedRandom implements Random {
  _ForcedRandom(this.value);

  final double value;

  @override
  double nextDouble() => value;

  @override
  bool nextBool() => value >= 0.5;

  @override
  int nextInt(int max) => (value * max).floor().clamp(0, max - 1);
}

/// In-memory WebSocketChannel double: the test plays the server by adding
/// text frames to [inbound] and closing with a chosen code.
class _StubChannel with StreamChannelMixin implements WebSocketChannel {
  final inbound = StreamController<Object?>.broadcast();

  /// Frames the client attempted to send.
  final outbound = <Object?>[];

  final _ready = Completer<void>();
  int? _closeCode;
  bool sinkClosed = false;

  @override
  Future<void> get ready => _ready.future;

  @override
  int? get closeCode => _closeCode;

  @override
  Stream<Object?> get stream => inbound.stream;

  @override
  WebSocketSink get sink => _StubSink(this);

  @override
  String? get closeReason => null;

  @override
  String? get protocol => null;

  void completeHandshake() {
    if (!_ready.isCompleted) _ready.complete();
  }

  void failHandshake() {
    if (!_ready.isCompleted) {
      _ready.completeError(WebSocketChannelException('handshake refused'));
    }
  }

  /// Server pushes one text frame.
  void emitText(Object? json) {
    inbound.add(json is String ? json : jsonEncode(json));
  }

  /// Server terminates the connection with [code].
  void closeFromServer(int code) {
    _closeCode = code;
    inbound.close();
  }
}

class _StubSink implements WebSocketSink {
  _StubSink(this.channel);

  final _StubChannel channel;

  @override
  void add(Object? data) => channel.outbound.add(data);

  @override
  void addError(Object error, [StackTrace? stackTrace]) {}

  @override
  Future<void> addStream(Stream<Object?> stream) async {}

  @override
  Future<void> close([int? closeCode, String? closeReason]) async {
    channel.sinkClosed = true;
  }

  @override
  Future<void> get done => Future.value();
}

/// Channel factory recording every connect attempt and handing back the
/// latest stub so tests can drive the wire.
class _StubFactory {
  final channels = <_StubChannel>[];
  final uris = <Uri>[];
  final headersSeen = <Map<String, String>>[];

  WebSocketChannel create(Uri uri, Map<String, String> headers) {
    uris.add(uri);
    headersSeen.add(Map<String, String>.of(headers));
    final channel = _StubChannel()..completeHandshake();
    channels.add(channel);
    return channel;
  }

  int get attempts => channels.length;

  _StubChannel get last => channels.last;
}

/// Lets queued microtasks and zero-duration timers settle.
Future<void> _settle() async {
  for (var i = 0; i < 5; i++) {
    await Future<void>.delayed(Duration.zero);
  }
}

String snapshotFrameJson(DateTime stamp, {int running = 0}) =>
    jsonEncode({
      'type': 'snapshot',
      'generated_at': stamp.toUtc().toIso8601String(),
      'data': {
        'running': [
          for (var i = 0; i < running; i++)
            {
              'id': 'r$i',
              'name': 'c$i',
              'image': 'img',
              'state': 'running',
              'status': '',
              'engine': 'podman',
            },
        ],
        'stopped': <Object?>[],
        'images': [],
        'volumes': [],
        'networks': [],
        'pods': [],
        'partial_errors': [],
      },
    });

void main() {
  group('parseSnapshotFrame', () {
    test('malformed payloads are ignored (null), never thrown', () {
      // Not even JSON.
      expect(parseSnapshotFrame('definitely not json'), isNull);
      // JSON but not an object.
      expect(parseSnapshotFrame('[1,2,3]'), isNull);
      // Missing type discriminator.
      expect(
        parseSnapshotFrame(jsonEncode({'data': {}})),
        isNull,
      );
      // Foreign frame type.
      expect(
        parseSnapshotFrame(jsonEncode({'type': 'log', 'data': {}})),
        isNull,
      );
      // Snapshot type without a data object.
      expect(parseSnapshotFrame(jsonEncode({'type': 'snapshot'})), isNull);
      expect(
        parseSnapshotFrame(jsonEncode({'type': 'snapshot', 'data': []})),
        isNull,
      );
      // Binary frames are not text and are skipped outright.
      expect(parseSnapshotFrame(<int>[1, 9, 9]), isNull);
    });

    test('a well-formed frame parses into typed payload', () {
      final stamp = DateTime.utc(2026, 8, 26, 12);
      final frame = parseSnapshotFrame(snapshotFrameJson(stamp, running: 3));
      expect(frame, isNotNull);
      expect(frame!.type, kSnapshotFrameType);
      expect(frame.generatedAt, stamp);
      expect(frame.snapshot.running, hasLength(3));
      expect(frame.snapshot.stopped, isEmpty);
    });
  });

  group('eventsUriFromBase', () {
    test('http upgrades to ws and joins /api/v1/events', () {
      final uri =
          eventsUriFromBase(Uri.parse('http://192.168.1.50:8080'));
      expect(uri.scheme, 'ws');
      expect(uri.host, '192.168.1.50');
      expect(uri.port, 8080);
      expect(uri.path, '/api/v1/events');
    });

    test('https upgrades to wss preserving base paths', () {
      final uri =
          eventsUriFromBase(Uri.parse('https://host.example/lazypod/'));
      expect(uri.scheme, 'wss');
      expect(uri.path, '/lazypod/api/v1/events');
    });
  });

  group('StreamSocket over a stub server', () {
    test('connect sends the bearer header at handshake and emits frames',
        () async {
      final factory = _StubFactory();
      final socket = StreamSocket(
        readToken: () async => 'tok-123',
        random: _ForcedRandom(0),
        channelFactory: factory.create,
      );
      addTearDown(socket.close);

      await socket.connect(Uri.parse('http://srv:8080'));
      await _settle();

      expect(factory.attempts, 1);
      expect(factory.uris.first.toString(), 'ws://srv:8080/api/v1/events');
      expect(factory.headersSeen.single['Authorization'], 'Bearer tok-123');
      expect(socket.state, StreamSocketState.open);

      final received = <SnapshotFrame>[];
      final sub = socket.frames.listen(received.add);
      addTearDown(sub.cancel);

      factory.last.emitText(snapshotFrameJson(DateTime.utc(2026, 1, 1)));
      await _settle();

      expect(received, hasLength(1));
      expect(received.single.snapshot.running, hasLength(0));
    });

    test('ordering guard drops stale and duplicate generated_at frames',
        () async {
      final factory = _StubFactory();
      final socket = StreamSocket(
        readToken: () async => 'tok',
        random: _ForcedRandom(0),
        channelFactory: factory.create,
      );
      addTearDown(socket.close);
      await socket.connect(Uri.parse('http://srv:8080'));
      await _settle();

      final received = <DateTime?>[];
      final sub = socket.frames.listen((f) => received.add(f.generatedAt));
      addTearDown(sub.cancel);

      final t1 = DateTime.utc(2026, 1, 1, 10);
      final t2 = DateTime.utc(2026, 1, 1, 11);
      final t3 = t2.add(const Duration(seconds: 1));

      factory.last.emitText(snapshotFrameJson(t2, running: 2));
      await _settle();

      // Older redelivery must not regress the applied inventory...
      factory.last.emitText(snapshotFrameJson(t1, running: 99));
      await _settle();
      // ...nor must an identical stamp pass the guard.
      factory.last.emitText(snapshotFrameJson(t2, running: 99));
      await _settle();
      // A strictly newer frame passes.
      factory.last.emitText(snapshotFrameJson(t3, running: 4));
      await _settle();

      expect(received, [t2, t3],
          reason: 'stale/duplicate frames are dropped before emission');
    });

    test('server close (1013 slow consumer) schedules a normal reconnect',
        () async {
      final factory = _StubFactory();
      final transitions = <StreamSocketState>[];
      final socket = StreamSocket(
        readToken: () async => 'tok',
        // Zero jitter collapses the first backoff cap to Duration.zero so
        // the reconnect timer is observable without real waiting.
        random: _ForcedRandom(0),
        channelFactory: factory.create,
      );
      addTearDown(socket.close);

      final statesSub = socket.states.listen(transitions.add);
      addTearDown(statesSub.cancel);

      await socket.connect(Uri.parse('http://srv:8080'));
      await _settle();
      expect(socket.state, StreamSocketState.open);

      factory.last.closeFromServer(1013);
      await _settle();

      expect(socket.lastCloseCode, 1013);
      expect(transitions, contains(StreamSocketState.backingOff));
      expect(factory.attempts, greaterThanOrEqualTo(2),
          reason: 'zero-delay backoff fires the next attempt immediately');
      expect(socket.state, StreamSocketState.open,
          reason: 'the fresh attempt completed its handshake');
    });

    test('close() stops supervision: no reconnect after user close',
        () async {
      final factory = _StubFactory();
      final socket = StreamSocket(
        readToken: () async => 'tok',
        random: _ForcedRandom(0),
        channelFactory: factory.create,
      );

      await socket.connect(Uri.parse('http://srv:8080'));
      await _settle();
      await socket.close();
      factory.last.closeFromServer(1013);
      await _settle();

      expect(factory.attempts, 1, reason: 'user-initiated close never dials');
      expect(socket.state, StreamSocketState.closed);
    });

    test('failed handshakes feed the backoff ladder too', () async {
      final factory = _StubFactory();
      final socket = StreamSocket(
        readToken: () async => 'tok',
        random: _ForcedRandom(0),
        channelFactory: factory.create,
      );
      addTearDown(socket.close);

      await socket.connect(Uri.parse('http://srv:8080'));
      // The server refuses the upgrade after the dial; with zero jitter
      // the recovery attempt completes its handshake immediately.
      factory.channels.first
        ..failHandshake()
        ..inbound.close();
      await _settle();

      expect(socket.state, StreamSocketState.open);
      expect(factory.attempts, greaterThanOrEqualTo(2),
          reason: 'refusal must not dead-end supervision');
    });

    testWidgets('bootstrap watchdog recycles a stream that never delivers',
        (tester) async {
      var instant = DateTime(2026, 8, 26, 12);
      final factory = _StubFactory();
      final socket = StreamSocket(
        readToken: () async => 'tok',
        random: _ForcedRandom(0),
        channelFactory: factory.create,
        now: () => instant,
      );
      addTearDown(socket.close);

      await socket.connect(Uri.parse('http://srv:8080'));
      await tester.pump();
      expect(factory.attempts, 1);

      // Simulated silence past the watchdog window with no opening frame:
      // the wedged connection is recycled through backoff.
      instant = instant.add(kWatchdogInterval + const Duration(seconds: 1));
      await tester.pump(kWatchdogInterval);
      await tester.pump(); // zero-delay backoff attempt fires.

      expect(factory.attempts, greaterThanOrEqualTo(2));

      // After the opening frame lands, idle silence must NOT recycle:
      // change-only delivery makes silence healthy.
      final quietFactoryAttempts = factory.attempts;
      factory.last.emitText(snapshotFrameJson(DateTime.utc(2026, 8, 26)));
      await tester.pump();
      instant = instant.add(kWatchdogInterval * 3);
      await tester.pump(kWatchdogInterval * 4);

      expect(factory.attempts, quietFactoryAttempts,
          reason: 'watchdog disarms permanently after the first frame');
    });
  });
}
