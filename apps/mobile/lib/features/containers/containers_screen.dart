import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../core/models/models.dart';
import '../../core/providers/containers_pager.dart';
import '../../core/utils/format.dart';
import '../../l10n/l10n.dart';
import '../widgets/connection_banner.dart';
import '../widgets/empty_state.dart';
import '../widgets/status_chip.dart';

/// Paginated container list with client-side state filter chips
/// (all/running/stopped) and pull-to-refresh.
///
/// Pagination: infinite scroll appends offset/limit pages from
/// GET /api/v1/containers.
class ContainersScreen extends ConsumerStatefulWidget {
  const ContainersScreen({super.key});

  @override
  ConsumerState<ContainersScreen> createState() => _ContainersScreenState();
}

class _ContainersScreenState extends ConsumerState<ContainersScreen> {
  static const double _loadMoreThreshold = 400;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final pagerAsync = ref.watch(containersPagerProvider);

    return Scaffold(
      appBar: AppBar(
        title: Text(l10n.containersTitle),
        actions: [
          IconButton(
            tooltip: l10n.refreshTooltip,
            icon: const Icon(Icons.refresh),
            onPressed: () =>
                ref.read(containersPagerProvider.notifier).refresh(),
          ),
        ],
      ),
      body: Column(
        children: [
          const ConnectionBanner(),
          Padding(
            padding: const EdgeInsets.fromLTRB(12, 8, 12, 0),
            child: _FilterChips(
              selected: pagerAsync.value?.filter ?? ContainerFilter.all,
              onSelected: (filter) => ref
                  .read(containersPagerProvider.notifier)
                  .setFilter(filter),
            ),
          ),
          Expanded(
            child: pagerAsync.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (error, _) => _ErrorView(
                message: '$error',
                onRetry: () =>
                    ref.invalidate(containersPagerProvider),
              ),
              data: (state) {
                final rows = state.filteredItems;
                return NotificationListener<ScrollNotification>(
                  onNotification: (notification) {
                    if (notification.metrics.extentAfter <
                        _loadMoreThreshold) {
                      ref
                          .read(containersPagerProvider.notifier)
                          .loadMore();
                    }
                    return false;
                  },
                  child: RefreshIndicator(
                    onRefresh: () =>
                        ref.read(containersPagerProvider.notifier).refresh(),
                    child: rows.isEmpty
                        ? ListView(
                            physics:
                                const AlwaysScrollableScrollPhysics(),
                            children: [
                              EmptyState(
                                icon: Icons.inventory_2_outlined,
                                title: l10n.containersEmptyTitle,
                                explanation: l10n.containersEmpty,
                                actionLabel: l10n.retryLabel,
                                onAction: () => ref
                                    .read(containersPagerProvider.notifier)
                                    .refresh(),
                              ),
                            ],
                          )
                        : Column(
                            children: [
                              if (state.isStale)
                                Align(
                                  alignment: Alignment.centerLeft,
                                  child: Padding(
                                    padding:
                                        const EdgeInsets.fromLTRB(12, 8, 12, 0),
                                    child: Chip(
                                      avatar: Icon(Icons.history,
                                          size: 18,
                                          color: Theme.of(context)
                                              .colorScheme
                                              .outline),
                                      label: Text(l10n.staleDataChip(
                                        formatDateTime(state.updatedAt),
                                      )),
                                    ),
                                  ),
                                ),
                              Expanded(
                                child: _ContainerList(
                                    rows: rows, state: state),
                              ),
                            ],
                          ),
                  ),
                );
              },
            ),
          ),
        ],
      ),
    );
  }
}

class _FilterChips extends StatelessWidget {
  const _FilterChips({required this.selected, required this.onSelected});

  final ContainerFilter selected;
  final ValueChanged<ContainerFilter> onSelected;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        children: [
          ChoiceChip(
            label: Text(l10n.filterAll),
            selected: selected == ContainerFilter.all,
            onSelected: (_) => onSelected(ContainerFilter.all),
          ),
          const SizedBox(width: 8),
          ChoiceChip(
            label: Text(l10n.filterRunning),
            selected: selected == ContainerFilter.running,
            onSelected: (_) => onSelected(ContainerFilter.running),
          ),
          const SizedBox(width: 8),
          ChoiceChip(
            label: Text(l10n.filterStopped),
            selected: selected == ContainerFilter.stopped,
            onSelected: (_) => onSelected(ContainerFilter.stopped),
          ),
        ],
      ),
    );
  }
}

class _ContainerList extends StatelessWidget {
  const _ContainerList({required this.rows, required this.state});

  final List<ContainerInfo> rows;
  final ContainersPageState state;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    return ListView.separated(
      physics: const AlwaysScrollableScrollPhysics(),
      itemCount: rows.length + 2,
      separatorBuilder: (_, _) => const Divider(height: 1),
      itemBuilder: (context, index) {
        // Footer slots: load-more spinner / error banner.
        if (index >= rows.length) {
          if (index == rows.length) {
            if (state.isLoadingMore) {
              return const Padding(
                padding: EdgeInsets.all(16),
                child: Center(child: CircularProgressIndicator()),
              );
            }
            return const SizedBox.shrink();
          }
          final error = state.loadMoreError;
          if (error != null) {
            return Padding(
              padding: const EdgeInsets.all(12),
              child: Text('${l10n.errorGeneric} $error',
                  style: Theme.of(context).textTheme.bodySmall),
            );
          }
          return const SizedBox.shrink();
        }

        final container = rows[index];
        return ListTile(
          leading: StatusDot(state: container.state),
          title: Text(
            container.name.isEmpty ? container.id : container.name,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          subtitle: Text(
            '${container.image}\n'
            '${container.state}${container.status.isEmpty ? '' : ' (${container.status})'}'
            '${container.engine.isEmpty ? '' : ' - ${container.engine}'}',
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
          ),
          isThreeLine: true,
          trailing: const Icon(Icons.chevron_right),
          onTap: () => context.go('/containers/${Uri.encodeComponent(container.id)}',
              extra: container),
        );
      },
    );
  }
}

class _ErrorView extends StatelessWidget {
  const _ErrorView({required this.message, this.onRetry});

  final String message;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    return ListView(
      physics: const AlwaysScrollableScrollPhysics(),
      children: [
        Padding(
          padding: const EdgeInsets.all(32),
          child: Column(
            children: [
              Icon(Icons.cloud_off_outlined,
                  size: 48, color: Theme.of(context).colorScheme.outline),
              const SizedBox(height: 12),
              Text(message, textAlign: TextAlign.center),
              if (onRetry != null) ...[
                const SizedBox(height: 12),
                FilledButton.tonal(onPressed: onRetry, child: Text(l10n.retryLabel)),
              ],
            ],
          ),
        ),
      ],
    );
  }
}
