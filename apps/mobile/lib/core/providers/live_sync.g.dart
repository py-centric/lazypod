// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'live_sync.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning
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

@ProviderFor(ConnectionController)
final connectionControllerProvider = ConnectionControllerProvider._();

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
final class ConnectionControllerProvider
    extends $NotifierProvider<ConnectionController, LiveConnectionStatus> {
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
  ConnectionControllerProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'connectionControllerProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$connectionControllerHash();

  @$internal
  @override
  ConnectionController create() => ConnectionController();

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(LiveConnectionStatus value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<LiveConnectionStatus>(value),
    );
  }
}

String _$connectionControllerHash() =>
    r'f9d661e42e7e699419775b4e1f0a8f984be84ea5';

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

abstract class _$ConnectionController extends $Notifier<LiveConnectionStatus> {
  LiveConnectionStatus build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref = this.ref as $Ref<LiveConnectionStatus, LiveConnectionStatus>;
    final element =
        ref.element
            as $ClassProviderElement<
              AnyNotifier<LiveConnectionStatus, LiveConnectionStatus>,
              LiveConnectionStatus,
              Object?,
              Object?
            >;
    return element.handleCreate(ref, build);
  }
}
