// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'providers.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning
/// Overridden with the eagerly-loaded instance in main(); never built here.

@ProviderFor(authState)
final authStateProvider = AuthStateProvider._();

/// Overridden with the eagerly-loaded instance in main(); never built here.

final class AuthStateProvider
    extends $FunctionalProvider<AuthState, AuthState, AuthState>
    with $Provider<AuthState> {
  /// Overridden with the eagerly-loaded instance in main(); never built here.
  AuthStateProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'authStateProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$authStateHash();

  @$internal
  @override
  $ProviderElement<AuthState> $createElement($ProviderPointer pointer) =>
      $ProviderElement(pointer);

  @override
  AuthState create(Ref ref) {
    return authState(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(AuthState value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<AuthState>(value),
    );
  }
}

String _$authStateHash() => r'31a98efcf87c1363c347099ded00a77526162183';

/// Keep-alive API client bound to the current AuthState.

@ProviderFor(apiClient)
final apiClientProvider = ApiClientProvider._();

/// Keep-alive API client bound to the current AuthState.

final class ApiClientProvider
    extends $FunctionalProvider<ApiClient, ApiClient, ApiClient>
    with $Provider<ApiClient> {
  /// Keep-alive API client bound to the current AuthState.
  ApiClientProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'apiClientProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$apiClientHash();

  @$internal
  @override
  $ProviderElement<ApiClient> $createElement($ProviderPointer pointer) =>
      $ProviderElement(pointer);

  @override
  ApiClient create(Ref ref) {
    return apiClient(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(ApiClient value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<ApiClient>(value),
    );
  }
}

String _$apiClientHash() => r'013d0f360064a2bed7090cfaa51a7ff1d2ebd9ab';

@ProviderFor(serverVersion)
final serverVersionProvider = ServerVersionProvider._();

final class ServerVersionProvider
    extends
        $FunctionalProvider<
          AsyncValue<ServerVersion>,
          ServerVersion,
          FutureOr<ServerVersion>
        >
    with $FutureModifier<ServerVersion>, $FutureProvider<ServerVersion> {
  ServerVersionProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'serverVersionProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$serverVersionHash();

  @$internal
  @override
  $FutureProviderElement<ServerVersion> $createElement(
    $ProviderPointer pointer,
  ) => $FutureProviderElement(pointer);

  @override
  FutureOr<ServerVersion> create(Ref ref) {
    return serverVersion(ref);
  }
}

String _$serverVersionHash() => r'3e773a47ca6caa778593b490a6d70f09fa46f6cf';

/// Connectivity changes; offline is an empty list or only `none` entries.
///
/// The underlying stream does not replay the current state on subscribe,
/// so consumers treat loading as online until the first event arrives.

@ProviderFor(connectivityStatus)
final connectivityStatusProvider = ConnectivityStatusProvider._();

/// Connectivity changes; offline is an empty list or only `none` entries.
///
/// The underlying stream does not replay the current state on subscribe,
/// so consumers treat loading as online until the first event arrives.

final class ConnectivityStatusProvider
    extends
        $FunctionalProvider<
          AsyncValue<List<ConnectivityResult>>,
          List<ConnectivityResult>,
          Stream<List<ConnectivityResult>>
        >
    with
        $FutureModifier<List<ConnectivityResult>>,
        $StreamProvider<List<ConnectivityResult>> {
  /// Connectivity changes; offline is an empty list or only `none` entries.
  ///
  /// The underlying stream does not replay the current state on subscribe,
  /// so consumers treat loading as online until the first event arrives.
  ConnectivityStatusProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'connectivityStatusProvider',
        isAutoDispose: true,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$connectivityStatusHash();

  @$internal
  @override
  $StreamProviderElement<List<ConnectivityResult>> $createElement(
    $ProviderPointer pointer,
  ) => $StreamProviderElement(pointer);

  @override
  Stream<List<ConnectivityResult>> create(Ref ref) {
    return connectivityStatus(ref);
  }
}

String _$connectivityStatusHash() =>
    r'90eaa0e3dcd34395c28956279426a9a43e53e8d1';

@ProviderFor(snapshotFrameBus)
final snapshotFrameBusProvider = SnapshotFrameBusProvider._();

final class SnapshotFrameBusProvider
    extends
        $FunctionalProvider<
          SnapshotFrameBus,
          SnapshotFrameBus,
          SnapshotFrameBus
        >
    with $Provider<SnapshotFrameBus> {
  SnapshotFrameBusProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'snapshotFrameBusProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$snapshotFrameBusHash();

  @$internal
  @override
  $ProviderElement<SnapshotFrameBus> $createElement($ProviderPointer pointer) =>
      $ProviderElement(pointer);

  @override
  SnapshotFrameBus create(Ref ref) {
    return snapshotFrameBus(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(SnapshotFrameBus value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<SnapshotFrameBus>(value),
    );
  }
}

String _$snapshotFrameBusHash() => r'04c8e3e38172136bd52c45b94f6ae0c4f5ae7cce';

@ProviderFor(snapshotCache)
final snapshotCacheProvider = SnapshotCacheProvider._();

final class SnapshotCacheProvider
    extends $FunctionalProvider<SnapshotCache, SnapshotCache, SnapshotCache>
    with $Provider<SnapshotCache> {
  SnapshotCacheProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'snapshotCacheProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$snapshotCacheHash();

  @$internal
  @override
  $ProviderElement<SnapshotCache> $createElement($ProviderPointer pointer) =>
      $ProviderElement(pointer);

  @override
  SnapshotCache create(Ref ref) {
    return snapshotCache(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(SnapshotCache value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<SnapshotCache>(value),
    );
  }
}

String _$snapshotCacheHash() => r'77fd3514f7fe7c76c3a4e3bf322d0ac234505f2a';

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

@ProviderFor(snapshot)
final snapshotProvider = SnapshotProvider._();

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

final class SnapshotProvider
    extends
        $FunctionalProvider<
          AsyncValue<SnapshotView>,
          SnapshotView,
          Stream<SnapshotView>
        >
    with $FutureModifier<SnapshotView>, $StreamProvider<SnapshotView> {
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
  SnapshotProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'snapshotProvider',
        isAutoDispose: true,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$snapshotHash();

  @$internal
  @override
  $StreamProviderElement<SnapshotView> $createElement(
    $ProviderPointer pointer,
  ) => $StreamProviderElement(pointer);

  @override
  Stream<SnapshotView> create(Ref ref) {
    return snapshot(ref);
  }
}

String _$snapshotHash() => r'8ce1a365e9fbf1ae5ba1fdb53b7aee2c3c67c748';

@ProviderFor(containerLogs)
final containerLogsProvider = ContainerLogsFamily._();

final class ContainerLogsProvider
    extends $FunctionalProvider<AsyncValue<LogPage>, LogPage, FutureOr<LogPage>>
    with $FutureModifier<LogPage>, $FutureProvider<LogPage> {
  ContainerLogsProvider._({
    required ContainerLogsFamily super.from,
    required (String, {String? engine, int tail}) super.argument,
  }) : super(
         retry: null,
         name: r'containerLogsProvider',
         isAutoDispose: true,
         dependencies: null,
         $allTransitiveDependencies: null,
       );

  @override
  String debugGetCreateSourceHash() => _$containerLogsHash();

  @override
  String toString() {
    return r'containerLogsProvider'
        ''
        '$argument';
  }

  @$internal
  @override
  $FutureProviderElement<LogPage> $createElement($ProviderPointer pointer) =>
      $FutureProviderElement(pointer);

  @override
  FutureOr<LogPage> create(Ref ref) {
    final argument = this.argument as (String, {String? engine, int tail});
    return containerLogs(
      ref,
      argument.$1,
      engine: argument.engine,
      tail: argument.tail,
    );
  }

  @override
  bool operator ==(Object other) {
    return other is ContainerLogsProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$containerLogsHash() => r'c55fbcc5badfae886e9c222fd886fd3fa9ed2d9c';

final class ContainerLogsFamily extends $Family
    with
        $FunctionalFamilyOverride<
          FutureOr<LogPage>,
          (String, {String? engine, int tail})
        > {
  ContainerLogsFamily._()
    : super(
        retry: null,
        name: r'containerLogsProvider',
        dependencies: null,
        $allTransitiveDependencies: null,
        isAutoDispose: true,
      );

  ContainerLogsProvider call(
    String containerId, {
    String? engine,
    int tail = 200,
  }) => ContainerLogsProvider._(
    argument: (containerId, engine: engine, tail: tail),
    from: this,
  );

  @override
  String toString() => r'containerLogsProvider';
}

@ProviderFor(containerInspect)
final containerInspectProvider = ContainerInspectFamily._();

final class ContainerInspectProvider
    extends
        $FunctionalProvider<
          AsyncValue<InspectResult>,
          InspectResult,
          FutureOr<InspectResult>
        >
    with $FutureModifier<InspectResult>, $FutureProvider<InspectResult> {
  ContainerInspectProvider._({
    required ContainerInspectFamily super.from,
    required (String, {String? engine}) super.argument,
  }) : super(
         retry: null,
         name: r'containerInspectProvider',
         isAutoDispose: true,
         dependencies: null,
         $allTransitiveDependencies: null,
       );

  @override
  String debugGetCreateSourceHash() => _$containerInspectHash();

  @override
  String toString() {
    return r'containerInspectProvider'
        ''
        '$argument';
  }

  @$internal
  @override
  $FutureProviderElement<InspectResult> $createElement(
    $ProviderPointer pointer,
  ) => $FutureProviderElement(pointer);

  @override
  FutureOr<InspectResult> create(Ref ref) {
    final argument = this.argument as (String, {String? engine});
    return containerInspect(ref, argument.$1, engine: argument.engine);
  }

  @override
  bool operator ==(Object other) {
    return other is ContainerInspectProvider && other.argument == argument;
  }

  @override
  int get hashCode {
    return argument.hashCode;
  }
}

String _$containerInspectHash() => r'05de0e2ef46f0940ccd03507348e06fdfc6c1a76';

final class ContainerInspectFamily extends $Family
    with
        $FunctionalFamilyOverride<
          FutureOr<InspectResult>,
          (String, {String? engine})
        > {
  ContainerInspectFamily._()
    : super(
        retry: null,
        name: r'containerInspectProvider',
        dependencies: null,
        $allTransitiveDependencies: null,
        isAutoDispose: true,
      );

  ContainerInspectProvider call(String containerId, {String? engine}) =>
      ContainerInspectProvider._(
        argument: (containerId, engine: engine),
        from: this,
      );

  @override
  String toString() => r'containerInspectProvider';
}

/// Foreground container-death alerting; started/stopped with pairing.

@ProviderFor(pollingAlertService)
final pollingAlertServiceProvider = PollingAlertServiceProvider._();

/// Foreground container-death alerting; started/stopped with pairing.

final class PollingAlertServiceProvider
    extends
        $FunctionalProvider<
          PollingAlertService,
          PollingAlertService,
          PollingAlertService
        >
    with $Provider<PollingAlertService> {
  /// Foreground container-death alerting; started/stopped with pairing.
  PollingAlertServiceProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'pollingAlertServiceProvider',
        isAutoDispose: true,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$pollingAlertServiceHash();

  @$internal
  @override
  $ProviderElement<PollingAlertService> $createElement(
    $ProviderPointer pointer,
  ) => $ProviderElement(pointer);

  @override
  PollingAlertService create(Ref ref) {
    return pollingAlertService(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(PollingAlertService value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<PollingAlertService>(value),
    );
  }
}

String _$pollingAlertServiceHash() =>
    r'2c55acd898de22413d8bb1f71974262c0ced9f18';
