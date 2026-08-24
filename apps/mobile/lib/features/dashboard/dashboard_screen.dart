import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import '../../core/models/models.dart';
import '../../core/providers/providers.dart';
import '../../l10n/l10n.dart';
import '../../core/utils/format.dart';
import '../widgets/connection_banner.dart';

/// Dashboard: server identity from GET /version plus live counts from
/// GET /api/v1/snapshot, with pull-to-refresh.
class DashboardScreen extends ConsumerWidget {
  const DashboardScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l10n = context.l10n;
    final versionAsync = ref.watch(serverVersionProvider);
    final snapshotAsync = ref.watch(snapshotProvider);

    // Foreground container-death alerts ride on the dashboard lifecycle.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (context.mounted) {
        ref.read(pollingAlertServiceProvider).start();
      }
    });

    return Scaffold(
      appBar: AppBar(
        title: Text(l10n.dashboardTitle),
        // PyCentric branding attribution rides under the toolbar title.
        bottom: PreferredSize(
          preferredSize: const Size.fromHeight(22),
          child: Padding(
            padding: const EdgeInsets.only(bottom: 6),
            child: Text(
              l10n.builtByPyCentric,
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ),
        ),
        actions: [
          IconButton(
            tooltip: l10n.refreshTooltip,
            icon: const Icon(Icons.refresh),
            onPressed: () {
              ref.invalidate(serverVersionProvider);
              ref.invalidate(snapshotProvider);
            },
          ),
          IconButton(
            tooltip: l10n.settingsTitle,
            icon: const Icon(Icons.settings_outlined),
            onPressed: () => context.go('/servers'),
          ),
        ],
      ),
      body: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const ConnectionBanner(),
          Expanded(
            child: RefreshIndicator(
              onRefresh: () async {
                ref.invalidate(serverVersionProvider);
                ref.invalidate(snapshotProvider);
              },
              child: ListView(
                physics: const AlwaysScrollableScrollPhysics(),
                padding: const EdgeInsets.all(16),
                children: [
                  _QuickNav(onContainersTap: () => context.go('/containers')),
                  const SizedBox(height: 12),
                  versionAsync.when(
                    loading: () =>
                        const Center(child: CircularProgressIndicator()),
                    error: (error, _) => _ErrorCard(
                      message: l10n.errorGeneric,
                      detail: '$error',
                      onRetry: () => ref.invalidate(serverVersionProvider),
                    ),
                    data: (version) => _ServerCard(version: version),
                  ),
                  const SizedBox(height: 16),
                  snapshotAsync.when(
                    loading: () =>
                        const Center(child: CircularProgressIndicator()),
                    error: (error, _) => _ErrorCard(
                      message: l10n.dashboardSnapshotUnavailable,
                      detail: '$error',
                      onRetry: () => ref.invalidate(snapshotProvider),
                    ),
                    data: (view) => _SnapshotGrid(
                      snapshot: view.snapshot,
                      isStale: view.isStale,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _ServerCard extends ConsumerWidget {
  const _ServerCard({required this.version});

  final ServerVersion version;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l10n = context.l10n;
    final colorScheme = Theme.of(context).colorScheme;
    return Card(
      margin: EdgeInsets.zero,
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(Icons.dns_rounded, color: colorScheme.primary),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    version.name,
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                ),
                // Capability badge: actions are gated server-side.
                Chip(
                  avatar: Icon(
                    version.hasActions ? Icons.bolt : Icons.block,
                    size: 18,
                    color: version.hasActions
                        ? colorScheme.primary
                        : colorScheme.outline,
                  ),
                  label: Text(version.hasActions
                      ? l10n.capabilityActionsOn
                      : l10n.capabilityActionsOff),
                ),
              ],
            ),
            const SizedBox(height: 8),
            Wrap(
              spacing: 24,
              runSpacing: 4,
              children: [
                _KeyValue(label: l10n.versionLabel, value: version.version),
                _KeyValue(label: l10n.apiVersionLabel, value: version.apiVersion),
              ],
            ),
          ],
        ),
      ),
    );
  }
}

class _SnapshotGrid extends StatelessWidget {
  const _SnapshotGrid({required this.snapshot, this.isStale = false});

  final Snapshot snapshot;
  final bool isStale;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        // Stale-data marker: rows survive offline refresh failures.
        if (isStale) ...[
          Align(
            alignment: Alignment.centerLeft,
            child: Chip(
              avatar: Icon(Icons.history,
                  size: 18, color: Theme.of(context).colorScheme.outline),
              label: Text(l10n.staleDataChip(
                formatDateTime(snapshot.generatedAt),
              )),
            ),
          ),
          const SizedBox(height: 4),
        ],
        LayoutBuilder(builder: (context, constraints) {
          final columns = constraints.maxWidth > 600 ? 3 : 2;
          return GridView.count(
            crossAxisCount: columns,
            shrinkWrap: true,
            physics: const NeverScrollableScrollPhysics(),
            mainAxisSpacing: 12,
            crossAxisSpacing: 12,
            childAspectRatio: 2.6,
            children: [
              _CountCard(icon: Icons.play_arrow_rounded, label: l10n.cardRunning, count: snapshot.running.length),
              _CountCard(icon: Icons.stop_circle_outlined, label: l10n.cardStopped, count: snapshot.stopped.length),
              _CountCard(icon: Icons.image_outlined, label: l10n.cardImages, count: snapshot.images),
              _CountCard(icon: Icons.storage_outlined, label: l10n.cardVolumes, count: snapshot.volumes),
              _CountCard(icon: Icons.lan_outlined, label: l10n.cardNetworks, count: snapshot.networks),
              _CountCard(icon: Icons.workspaces_outlined, label: l10n.cardPods, count: snapshot.pods),
            ],
          );
        }),
        if (snapshot.partialErrors.isNotEmpty) ...[
          const SizedBox(height: 12),
          Card(
            margin: EdgeInsets.zero,
            color: Theme.of(context).colorScheme.errorContainer,
            child: Padding(
              padding: const EdgeInsets.all(12),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      Icon(Icons.warning_amber_outlined,
                          size: 20,
                          color: Theme.of(context).colorScheme.onErrorContainer),
                      const SizedBox(width: 8),
                      Expanded(
                        child: Text(
                          l10n.dashboardPartialErrorsTitle,
                          style: TextStyle(
                            fontWeight: FontWeight.w600,
                            color: Theme.of(context).colorScheme.onErrorContainer,
                          ),
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 8),
                  ...snapshot.partialErrors.map(
                    (e) => Text(
                      '- $e',
                      style: TextStyle(
                          color: Theme.of(context).colorScheme.onErrorContainer),
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
        const SizedBox(height: 12),
        Align(
          alignment: Alignment.centerRight,
          child: Text(
            formatDateTime(snapshot.generatedAt).isEmpty
                ? ''
                : l10n.dashboardGeneratedAt(formatDateTime(snapshot.generatedAt)),
            style: Theme.of(context).textTheme.bodySmall,
          ),
        ),
      ],
    );
  }
}

class _CountCard extends StatelessWidget {
  const _CountCard({
    required this.icon,
    required this.label,
    required this.count,
  });

  final IconData icon;
  final String label;
  final int count;

  @override
  Widget build(BuildContext context) {
    final colorScheme = Theme.of(context).colorScheme;
    return Card(
      margin: EdgeInsets.zero,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 12),
        child: Row(
          children: [
            Icon(icon, color: colorScheme.primary),
            const SizedBox(width: 10),
            Expanded(child: Text(label, overflow: TextOverflow.ellipsis)),
            Text('$count', style: Theme.of(context).textTheme.titleLarge),
          ],
        ),
      ),
    );
  }
}

class _KeyValue extends StatelessWidget {
  const _KeyValue({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text('$label: ', style: Theme.of(context).textTheme.bodySmall),
        SelectableText(value, style: Theme.of(context).textTheme.bodySmall),
      ],
    );
  }
}

class _ErrorCard extends StatelessWidget {
  const _ErrorCard({required this.message, required this.detail, this.onRetry});

  final String message;
  final String detail;
  final VoidCallback? onRetry;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    return Card(
      margin: EdgeInsets.zero,
      color: Theme.of(context).colorScheme.errorContainer,
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(message,
                style: TextStyle(
                    color: Theme.of(context).colorScheme.onErrorContainer,
                    fontWeight: FontWeight.w600)),
            const SizedBox(height: 8),
            Text(detail,
                style: TextStyle(
                    fontSize: 12,
                    color: Theme.of(context).colorScheme.onErrorContainer)),
            if (onRetry != null) ...[
              const SizedBox(height: 8),
              TextButton(onPressed: onRetry, child: Text(l10n.retryLabel)),
            ],
          ],
        ),
      ),
    );
  }
}

/// Entry point to the container list; without it the monitoring flow is
/// unreachable from the dashboard.
class _QuickNav extends StatelessWidget {
  const _QuickNav({required this.onContainersTap});

  final VoidCallback onContainersTap;

  @override
  Widget build(BuildContext context) {
    return Card(
      child: ListTile(
        leading: const Icon(Icons.inventory_2_outlined),
        title: Text(context.l10n.navContainers),
        trailing: const Icon(Icons.chevron_right),
        onTap: onContainersTap,
      ),
    );
  }
}
