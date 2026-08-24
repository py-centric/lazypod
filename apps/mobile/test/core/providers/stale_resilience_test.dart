import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/api/api_client.dart';
import 'package:lazypod_mobile/core/models/models.dart';
import 'package:lazypod_mobile/core/providers/containers_pager.dart';
import 'package:lazypod_mobile/core/providers/providers.dart';

/// ApiClient stub whose snapshot/page fetches can be forced to fail,
/// simulating an offline refresh after data was already loaded.
class _FlakyApi implements ApiClient {
  _FlakyApi(this._snapshot);

  final Snapshot _snapshot;
  bool failSnapshots = false;
  bool failPages = false;

  @override
  Future<Snapshot> snapshot() async {
    if (failSnapshots) {
      throw const ApiException(
          code: 'network', message: 'offline', requestId: 'r1');
    }
    return _snapshot;
  }

  @override
  Future<Paged<ContainerInfo>> containersPage({
    int offset = 0,
    int limit = 25,
    String? engine,
  }) async {
    if (failPages) {
      throw const ApiException(
          code: 'network', message: 'offline', requestId: 'r2');
    }
    return Paged<ContainerInfo>(
      items: [
        ContainerInfo(
          id: 'c$offset',
          name: 'web',
          image: 'nginx:latest',
          state: 'running',
          status: '',
          engine: 'podman',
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

Snapshot _snapshot({required int runningCount}) => Snapshot(
      running: List.generate(
        runningCount,
        (i) => ContainerInfo(
            id: 'r$i',
            name: 'a$i',
            image: '',
            state: 'running',
            status: '',
            engine: ''),
      ),
      stopped: const [],
      images: 1,
      volumes: 1,
      networks: 1,
      pods: 0,
      partialErrors: const [],
      generatedAt: DateTime(2026, 1, 1, 12),
    );

void main() {
  test('snapshot keeps cached rows flagged stale after a failed refresh',
      () async {
    final api = _FlakyApi(_snapshot(runningCount: 3));
    final container =
        ProviderContainer(overrides: [apiClientProvider.overrideWithValue(api)]);
    addTearDown(container.dispose);
    // Subscription keeps the autoDispose provider alive across reads.
    final sub = container.listen(snapshotProvider, (_, _) {});
    addTearDown(sub.close);

    final fresh = await container.read(snapshotProvider.future);
    expect(fresh.isStale, isFalse);
    expect(fresh.snapshot.running.length, 3);

    api.failSnapshots = true;
    container.invalidate(snapshotProvider);

    final stale = await container.read(snapshotProvider.future);
    expect(stale.isStale, isTrue);
    expect(stale.snapshot.running.length, 3, reason: 'cached grid survives');
  });

  test('cold snapshot failure with no cache still surfaces the error',
      () async {
    final api = _FlakyApi(_snapshot(runningCount: 0))..failSnapshots = true;
    final container =
        ProviderContainer(overrides: [apiClientProvider.overrideWithValue(api)]);
    addTearDown(container.dispose);

    // Riverpod 3 attaches rebuild errors to the emitted AsyncValue rather
    // than completing .future, so observe states through a subscription.
    Object? observed;
    final sub = container.listen(
      snapshotProvider,
      (_, next) => observed = next,
      fireImmediately: true,
    );
    addTearDown(sub.close);

    await Future<void>.delayed(const Duration(milliseconds: 10));

    final state = observed! as AsyncValue<SnapshotView>;
    expect(state.hasError, isTrue);
    expect(state.error, isA<ApiException>());
  });

  test('containers pager retains rows and flags stale on failed re-fetch',
      () async {
    final api = _FlakyApi(_snapshot(runningCount: 0));
    final container =
        ProviderContainer(overrides: [apiClientProvider.overrideWithValue(api)]);
    addTearDown(container.dispose);
    final sub = container.listen(containersPagerProvider, (_, _) {});
    addTearDown(sub.close);

    final fresh = await container.read(containersPagerProvider.future);
    expect(fresh.isStale, isFalse);
    expect(fresh.items, hasLength(1));

    api.failPages = true;
    // refresh() must not wipe the grid; the cache fallback kicks in.
    await container.read(containersPagerProvider.notifier).refresh();

    final stale = container.read(containersPagerProvider).value;
    expect(stale, isNotNull);
    expect(stale!.isStale, isTrue);
    expect(stale.items, hasLength(1));
  });
}
