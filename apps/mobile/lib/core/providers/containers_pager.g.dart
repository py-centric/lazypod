// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'containers_pager.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning

@ProviderFor(containersPageCache)
final containersPageCacheProvider = ContainersPageCacheProvider._();

final class ContainersPageCacheProvider
    extends
        $FunctionalProvider<
          ContainersPageCache,
          ContainersPageCache,
          ContainersPageCache
        >
    with $Provider<ContainersPageCache> {
  ContainersPageCacheProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'containersPageCacheProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$containersPageCacheHash();

  @$internal
  @override
  $ProviderElement<ContainersPageCache> $createElement(
    $ProviderPointer pointer,
  ) => $ProviderElement(pointer);

  @override
  ContainersPageCache create(Ref ref) {
    return containersPageCache(ref);
  }

  /// {@macro riverpod.override_with_value}
  Override overrideWithValue(ContainersPageCache value) {
    return $ProviderOverride(
      origin: this,
      providerOverride: $SyncValueProvider<ContainersPageCache>(value),
    );
  }
}

String _$containersPageCacheHash() =>
    r'17143759c44bcb4abd8e0413efbc8410bf166959';

@ProviderFor(ContainersPager)
final containersPagerProvider = ContainersPagerProvider._();

final class ContainersPagerProvider
    extends $AsyncNotifierProvider<ContainersPager, ContainersPageState> {
  ContainersPagerProvider._()
    : super(
        from: null,
        argument: null,
        retry: null,
        name: r'containersPagerProvider',
        isAutoDispose: false,
        dependencies: null,
        $allTransitiveDependencies: null,
      );

  @override
  String debugGetCreateSourceHash() => _$containersPagerHash();

  @$internal
  @override
  ContainersPager create() => ContainersPager();
}

String _$containersPagerHash() => r'945d9ab20fbce34bb480f6ebc4d84255f08a04a1';

abstract class _$ContainersPager extends $AsyncNotifier<ContainersPageState> {
  FutureOr<ContainersPageState> build();
  @$mustCallSuper
  @override
  WhenComplete runBuild() {
    final ref =
        this.ref as $Ref<AsyncValue<ContainersPageState>, ContainersPageState>;
    final element =
        ref.element
            as $ClassProviderElement<
              AnyNotifier<AsyncValue<ContainersPageState>, ContainersPageState>,
              AsyncValue<ContainersPageState>,
              Object?,
              Object?
            >;
    return element.handleCreate(ref, build);
  }
}
