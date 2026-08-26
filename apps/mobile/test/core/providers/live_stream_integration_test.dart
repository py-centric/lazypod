import 'dart:async';
import 'dart:convert';
import 'dart:math';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/api/api_client.dart';
import 'package:lazypod_mobile/core/auth/auth_state.dart';
import 'package:lazypod_mobile/core/auth/token_store.dart';
import 'package:lazypod_mobile/core/models/models.dart';
import 'package:lazypod_mobile/core/providers/containers_pager.dart';
import 'package:lazypod_mobile/core/providers/live_sync.dart';
import 'package:lazypod_mobile/core/providers/providers.dart';
import 'package:lazypod_mobile/core/ws/stream_socket.dart';
import 'package:stream_channel/stream_channel.dart';
import 'package:web_socket_channel/web_socket_channel.dart';

/// Deterministic jitter: every reconnect delay collapses to zero so the
/// backoff timer fires within the test's settle windows.
class _ForcedRandom implements Random {
  @override
  double nextDouble() => 0;

  @override
  bool nextBool() => true;

  @override
  int nextInt(int max) => 0;
}

/// In-memory channel double driven by the test acting as the server.
class _StubChannel with StreamChannelMixin implements WebSocketChannel {
  final inbound = StreamController<Object?>.broadcast();
  final _ready = Completer<void>();

  int? _closeCode;

  @override
  Future<void> get ready => _ready.future;

  @override
  Stream<Object?> get stream => inbound.stream;

  @override
  WebSocketSink get sink => _StubSink(this);

  @override
  int? get closeCode => _closeCode;

  @override
  String? get closeReason => null;

  @override
  String? get protocol => null;

  void open() {
    if (!_ready.isCompleted) _ready.complete();
  }

  void emit(Map<String, Object?> frame) => inbound.add(jsonEncode(frame));

  void terminate(int code) {
    _closeCode = code;
    inbound.close();
  }
}

class _StubSink implements WebSocketSink {
  _StubSink(this.channel);

  final _StubChannel channel;

  @override
  void add(Object? data) {}

  @override
  void addError(Object error, [StackTrace? stackTrace]) {}

  @override
  Future<void> addStream(Stream<Object?> stream) async {}

  @override
  Future<void> close([int? closeCode, String? closeReason]) async {}

  @override
  Future<void> get done => Future.value();
}

/// ApiClient double counting REST snapshot calls; the integration asserts
/// live frames never trigger additional calls.
class _CountingApi implements ApiClient {
  int snapshotCalls = 0;

  Snapshot buildSnapshot(DateTime stamp, int runningCount) => Snapshot(
        running: List.generate(
          runningCount,
          (i) => ContainerInfo(
            id: 'live-$i',
            name: 'web-$i',
            image: 'nginx',
            state: 'running',
            status: '',
            engine: 'podman',
          ),
        ),
        stopped: const [],
        images: 2,
        volumes: 3,
        networks: 1,
        pods: 0,
        partialErrors: const [],
        generatedAt: stamp,
      );

  @override
  Future<Snapshot> snapshot() async {
    snapshotCalls += 1;
    return buildSnapshot(DateTime.utc(2026, 8, 26, 9), 2);
  }

  @override
  Future<Paged<ContainerInfo>> containersPage({
    int offset = 0,
    int limit = 25,
    String? engine,
  }) async {
    return Paged<ContainerInfo>(
      items: [
        ContainerInfo(
          id: 'rest-0',
          name: 'from-rest',
          image: 'redis',
          state: 'running',
          status: '',
          engine: 'docker',
        ),
      ],
      total: 5,
      offset: offset,
      limit: limit,
    );
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

Map<String, Object?> frameJson(DateTime stamp, int running, {int stopped = 0}) =>
    {
      'type': 'snapshot',
      'generated_at': stamp.toUtc().toIso8601String(),
      'data': {
        'running': [
          for (var i = 0; i < running; i++)
            {
              'id': 'live-$i',
              'name': 'web-$i',
              'image': 'nginx',
              'state': 'running',
              'status': '',
              'engine': 'podman',
            },
        ],
        'stopped': [
          for (var i = 0; i < stopped; i++)
            {
              'id': 'halted-$i',
              'name': 'batch-$i',
              'image': 'busybox',
              'state': 'exited',
              'status': '',
              'engine': 'podman',
            },
        ],
        // Collections, matching the canonical wire encoding; counts are
        // derived client-side from their lengths.
        'images': [
          {'id': 'img-a'},
          {'id': 'img-b'},
        ],
        'volumes': [
          {'name': 'vol-1'},
          {'name': 'vol-2'},
          {'name': 'vol-3'},
        ],
        'networks': [
          {'name': 'net-1'},
        ],
        'pods': [],
        'partial_errors': <Object?>[],
      },
    };

Future<void> _settle() async {
  for (var i = 0; i < 6; i++) {
    await Future<void>.delayed(Duration.zero);
  }
}

void main() {
  test('live frames feed dashboard and containers without REST refetch',
      () async {
    final api = _CountingApi();
    final auth = AuthState(MemoryTokenStore());
    await auth.pair('http://srv.example:8080', 'tok-abc');

    final channels = <_StubChannel>[];
    final socket = StreamSocket(
      readToken: () async => auth.token,
      random: _ForcedRandom(),
      channelFactory: (uri, headers) {
        expect(uri.toString(), 'ws://srv.example:8080/api/v1/events');
        expect(headers['Authorization'], 'Bearer tok-abc');
        final channel = _StubChannel()..open();
        channels.add(channel);
        return channel;
      },
    );

    final container = ProviderContainer(
      overrides: [
        authStateProvider.overrideWithValue(auth),
        apiClientProvider.overrideWithValue(api),
      ],
    );
    addTearDown(container.dispose);

    final controller = container.read(connectionControllerProvider.notifier)
      ..socketFactory = () => socket;

    // Subscribe both consumers up front so the autoDispose dashboard
    // provider stays alive across the whole scenario.
    final snapshots = <AsyncValue<SnapshotView>>[];
    final snapSub = container.listen(
      snapshotProvider,
      (_, next) => snapshots.add(next),
      fireImmediately: true,
    );
    addTearDown(snapSub.close);

    await controller.start();
    await _settle();

    // REST cold start happened exactly once.
    expect(api.snapshotCalls, 1);
    final initial = snapshots.last.value!;
    expect(initial.isStale, isFalse);
    expect(initial.snapshot.running.length, 2);

    // Containers pager loaded its first page over REST as usual.
    final pagerBefore =
        await container.read(containersPagerProvider.future);
    expect(pagerBefore.items.single.id, 'rest-0');

    // Server pushes an authoritative full-replace over the stream.
    final t2 = DateTime.utc(2026, 8, 26, 10);
    channels.last.emit(frameJson(t2, 5, stopped: 2));
    await _settle();

    // Dashboard counts updated in place: still exactly one REST call.
    expect(api.snapshotCalls, 1,
        reason: 'live replaces must bypass the REST path');
    final live = snapshots.last.value!;
    expect(live.isStale, isFalse);
    expect(live.snapshot.running.length, 5);
    expect(live.snapshot.volumes, 3);

    // Containers pager source-of-truth swapped to the live inventory.
    final pagerLive = container.read(containersPagerProvider).value!;
    expect(pagerLive.items, hasLength(7));
    expect(pagerLive.hasMore, isFalse,
        reason: 'running+stopped cover the whole inventory');
    expect(pagerLive.filter, ContainerFilter.all);

    // A stale frame (older generated_at) is dropped upstream: no change.
    channels.last.emit(
      frameJson(t2.subtract(const Duration(minutes: 1)), 99),
    );
    await _settle();

    expect(api.snapshotCalls, 1);
    expect(snapshots.last.value!.snapshot.running.length, 5);
    expect(container.read(containersPagerProvider).value!.items, hasLength(7));

    // Server drops us with the slow-consumer code: reconnect is scheduled
    // (observable through a fresh factory invocation) without any REST.
    channels.last.terminate(1013);
    await _settle();

    expect(socket.lastCloseCode, 1013);
    expect(channels.length, greaterThanOrEqualTo(2),
        reason: 'backoff timer must schedule the next attempt');
    expect(api.snapshotCalls, 1,
        reason: 'reconnecting must not fall back to REST polling');

    await controller.stop();
  });

  test('controller lifecycle maps socket states to banner statuses', () async {
    final api = _CountingApi();
    final auth = AuthState(MemoryTokenStore());
    await auth.pair('http://srv.example:8080', 'tok-abc');

    final channels = <_StubChannel>[];
    final socket = StreamSocket(
      readToken: () async => auth.token,
      random: _ForcedRandom(),
      channelFactory: (_, _) {
        final channel = _StubChannel()..open();
        channels.add(channel);
        return channel;
      },
    );

    final container = ProviderContainer(
      overrides: [
        authStateProvider.overrideWithValue(auth),
        apiClientProvider.overrideWithValue(api),
      ],
    );
    addTearDown(container.dispose);

    final statuses = <LiveConnectionStatus>[];
    final sub = container.listen(
      connectionControllerProvider,
      (_, next) => statuses.add(next),
    );
    addTearDown(sub.close);

    final controller = container.read(connectionControllerProvider.notifier)
      ..socketFactory = () => socket;

    await controller.start();
    await _settle();

    expect(statuses, contains(LiveConnectionStatus.connecting));
    expect(statuses.last, LiveConnectionStatus.live);

    channels.last.terminate(1013);
    await _settle();
    expect(statuses, contains(LiveConnectionStatus.reconnecting));
    expect(statuses.last, LiveConnectionStatus.live,
        reason: 'zero-delay backoff reconnects and returns to live');

    await controller.pause();
    await _settle();
    expect(statuses.last, LiveConnectionStatus.idle);

    await controller.stop();
  });

  test('resume performs exactly one REST refetch per foregrounding',
      () async {
    final api = _CountingApi();
    final auth = AuthState(MemoryTokenStore());
    await auth.pair('http://srv.example:8080', 'tok-abc');

    final channels = <_StubChannel>[];
    final socket = StreamSocket(
      readToken: () async => auth.token,
      random: _ForcedRandom(),
      channelFactory: (_, _) {
        final channel = _StubChannel()..open();
        channels.add(channel);
        return channel;
      },
    );

    final container = ProviderContainer(
      overrides: [
        authStateProvider.overrideWithValue(auth),
        apiClientProvider.overrideWithValue(api),
      ],
    );
    addTearDown(container.dispose);

    final snapSub = container.listen(snapshotProvider, (_, _) {});
    addTearDown(snapSub.close);
    final pagerSub = container.listen(containersPagerProvider, (_, _) {});
    addTearDown(pagerSub.close);

    final controller = container.read(connectionControllerProvider.notifier)
      ..socketFactory = () => socket;

    await controller.start();
    await _settle();
    final callsAfterStart = api.snapshotCalls;
    expect(callsAfterStart, 1);

    // Resume while connected: heals caches once, keeps one socket.
    await controller.resume();
    await _settle();

    expect(api.snapshotCalls, callsAfterStart + 1,
        reason: 'resume adds exactly one REST refetch');
    expect(channels.length, 1, reason: 'resume must not duplicate sockets');

    await controller.pause();
    await controller.resume();
    await _settle();

    // After pause the socket was closed cleanly; resume reopens it and
    // refetches REST once more.
    expect(channels.length, 2);
    expect(api.snapshotCalls, callsAfterStart + 2);

    await controller.stop();
  });
}
