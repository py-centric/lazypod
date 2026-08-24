// GENERATED CODE - DO NOT MODIFY BY HAND

part of 'containers_pager.dart';

// **************************************************************************
// RiverpodGenerator
// **************************************************************************

// GENERATED CODE - DO NOT MODIFY BY HAND
// ignore_for_file: type=lint, type=warning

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

String _$containersPagerHash() => r'4890147d8d1b7841a75442a1322b89a32aeac694';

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
