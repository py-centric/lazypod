import 'package:riverpod_annotation/riverpod_annotation.dart';

import '../models/models.dart';
import 'providers.dart';

part 'containers_pager.g.dart';

enum ContainerFilter { all, running, stopped }

/// Accumulated pagination state for the containers list.
class ContainersPageState {
  ContainersPageState({
    required this.items,
    required this.total,
    required this.offset,
    required this.hasMore,
    required this.filter,
    DateTime? updatedAt,
    this.isStale = false,
    this.isLoadingMore = false,
    this.loadMoreError,
  }) : updatedAt = updatedAt ?? DateTime.now();

  final List<ContainerInfo> items;
  final int total;
  final int offset;

  /// True when more pages exist server-side beyond [items].
  final bool hasMore;

  /// Client-side filter applied on top of the loaded pages. The v1 API has
  /// no state query parameter yet, so filtering happens locally.
  /// TODO(api): push down a state filter once the contract grows one.
  final ContainerFilter filter;

  /// True when the rows came from the offline cache after a failed
  /// first-page fetch; rendered with a stale timestamp chip.
  final bool isStale;

  /// Wall-clock time of the last successful server fetch; drives the
  /// stale timestamp chip.
  final DateTime updatedAt;
  final bool isLoadingMore;

  /// Non-fatal failure of the last loadMore attempt; previously loaded rows
  /// remain visible. Cleared on the next successful page or refresh.
  final Object? loadMoreError;

  List<ContainerInfo> get filteredItems {
    switch (filter) {
      case ContainerFilter.all:
        return items;
      case ContainerFilter.running:
        return items.where((c) => c.state == 'running').toList(growable: false);
      case ContainerFilter.stopped:
        // Anything not currently running counts as stopped (exited, dead,
        // created, paused...).
        return items.where((c) => c.state != 'running').toList(growable: false);
    }
  }

  ContainersPageState copyWith({
    List<ContainerInfo>? items,
    int? total,
    int? offset,
    bool? hasMore,
    ContainerFilter? filter,
    DateTime? updatedAt,
    bool? isStale,
    bool? isLoadingMore,
    Object? Function()? loadMoreError,
  }) {
    return ContainersPageState(
      items: items ?? this.items,
      total: total ?? this.total,
      offset: offset ?? this.offset,
      hasMore: hasMore ?? this.hasMore,
      filter: filter ?? this.filter,
      updatedAt: updatedAt ?? this.updatedAt,
      isStale: isStale ?? this.isStale,
      isLoadingMore: isLoadingMore ?? this.isLoadingMore,
      loadMoreError:
          loadMoreError != null ? loadMoreError() : this.loadMoreError,
    );
  }
}

/// Last successfully loaded page state, kept alive across provider
/// rebuilds so a failed first fetch degrades to cached rows instead of
/// an error view wiping the list.
class ContainersPageCache {
  ContainersPageState? latest;
}

@Riverpod(keepAlive: true)
ContainersPageCache containersPageCache(Ref ref) => ContainersPageCache();

@Riverpod(keepAlive: true)
class ContainersPager extends _$ContainersPager {
  static const int _pageSize = 25;

  ContainerFilter _filter = ContainerFilter.all;

  @override
  Future<ContainersPageState> build() => _fetchFirstPage();

  Future<ContainersPageState> _fetchFirstPage() async {
    final api = ref.watch(apiClientProvider);
    final cache = ref.read(containersPageCacheProvider);
    try {
      final page = await api.containersPage(offset: 0, limit: _pageSize);
      final fresh = ContainersPageState(
        items: page.items.toList(),
        total: page.total,
        offset: page.items.length,
        hasMore: page.items.length < page.total,
        filter: _filter,
        isStale: false,
        isLoadingMore: false,
      );
      cache.latest = fresh;
      return fresh;
    } catch (error, stackTrace) {
      // Offline resilience: keep previously loaded rows visible and flag
      // them stale instead of replacing the grid with an error card.
      final cached = cache.latest;
      if (cached != null) {
        return cached.copyWith(isStale: true, loadMoreError: () => null);
      }
      Error.throwWithStackTrace(error, stackTrace);
    }
  }

  /// Pull-to-refresh: resets to the first page while keeping the filter.
  Future<void> refresh() async {
    try {
      state = AsyncValue.data(await _fetchFirstPage());
    } catch (error, stackTrace) {
      // Surface as reload failure but keep prior data when present,
      // marking it stale so the UI can show the timestamp chip.
      final previous = state.value;
      if (previous == null) {
        state = AsyncValue.error(error, stackTrace);
      } else {
        state = AsyncValue.data(
          previous.copyWith(loadMoreError: () => error, isStale: true),
        );
      }
    }
  }

  /// Infinite scroll: appends the next page when one exists.
  Future<void> loadMore() async {
    final current = state.value;
    if (current == null || current.isLoadingMore || !current.hasMore) return;
    state = AsyncValue.data(current.copyWith(isLoadingMore: true));
    try {
      final api = ref.watch(apiClientProvider);
      final page = await api.containersPage(
        offset: current.offset,
        limit: _pageSize,
      );
      final merged = <ContainerInfo>[
        ...current.items,
        ...page.items.where(
          (fresh) => !current.items.any((known) => known.id == fresh.id),
        ),
      ];
      state = AsyncValue.data(current.copyWith(
        items: merged,
        total: page.total,
        offset: merged.length,
        hasMore: merged.length < page.total,
        isLoadingMore: false,
        loadMoreError: () => null,
      ));
    } catch (error) {
      final current2 = state.value;
      if (current2 != null) {
        state = AsyncValue.data(
          current2.copyWith(isLoadingMore: false, loadMoreError: () => error),
        );
      }
    }
  }

  void setFilter(ContainerFilter filter) {
    final current = state.value;
    if (current == null || current.filter == filter) return;
    _filter = filter;
    state = AsyncValue.data(current.copyWith(filter: filter));
  }

  /// Authoritative full-replace from a live /api/v1/events snapshot frame.
  ///
  /// running[] plus stopped[] cover the entire server inventory, so the
  /// accumulated pages are swapped wholesale and pagination collapses
  /// (hasMore false) until the next REST refresh re-opens paging. A merge
  /// already in flight is allowed to land first; the next frame heals it.
  void applyLiveInventory(Snapshot snap) {
    final current = state.value;
    if (current != null && current.isLoadingMore) return;
    final items = <ContainerInfo>[...snap.running, ...snap.stopped];
    _filter = current?.filter ?? _filter;
    state = AsyncValue.data(
      ContainersPageState(
        items: items,
        total: items.length,
        offset: items.length,
        hasMore: false,
        filter: _filter,
        updatedAt: snap.generatedAt ?? DateTime.now(),
        isStale: false,
      ),
    );
  }
}
