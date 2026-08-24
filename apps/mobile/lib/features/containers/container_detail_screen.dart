import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/api/api_client.dart';
import '../../core/models/models.dart';
import '../../core/providers/containers_pager.dart';
import '../../core/providers/providers.dart';
import '../../core/router/app_router.dart';
import '../../core/utils/format.dart';
import '../../l10n/l10n.dart';
import '../widgets/action_buttons.dart';
import '../widgets/empty_state.dart';
import '../widgets/status_chip.dart';

/// Container detail with two tabs:
/// - Overview: identity fields + capability-gated start/stop actions.
/// - Inspect: raw JSON output of GET /api/v1/containers/{id}/inspect
///   (secrets are pre-redacted server-side).
class ContainerDetailScreen extends ConsumerStatefulWidget {
  const ContainerDetailScreen({
    super.key,
    required this.containerId,
    this.initialContainer,
  });

  final String containerId;
  final ContainerInfo? initialContainer;

  @override
  ConsumerState<ContainerDetailScreen> createState() =>
      _ContainerDetailScreenState();
}

class _ContainerDetailScreenState extends ConsumerState<ContainerDetailScreen> {
  late String _state;
  bool _dispatching = false;

  @override
  void initState() {
    super.initState();
    _state = widget.initialContainer?.state ?? '';
  }

  Future<void> _dispatch(String action, String? engine) async {
    final l10n = context.l10n;
    if (engine == null || engine.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(l10n.actionEngineMissing)),
      );
      return;
    }
    setState(() => _dispatching = true);
    try {
      await ref
          .read(apiClientProvider)
          .dispatchAction(
            'containers',
            widget.containerId,
            action,
            engine: engine,
          );
      if (!mounted) return;
      // Optimistic local state flip; authoritative state arrives on refresh.
      setState(() => _state = action == 'start' ? 'running' : 'exited');
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(l10n.actionQueued(
            action,
            widget.initialContainer?.name ?? widget.containerId,
          )),
        ),
      );
      ref.invalidate(snapshotProvider);
      ref.invalidate(containersPagerProvider);
    } on AuthFailure {
      if (!mounted) return;
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(l10n.errorAuthExpired)));
    } catch (error) {
      if (!mounted) return;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(l10n.actionFailed('$error'))),
      );
    } finally {
      if (mounted) setState(() => _dispatching = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final capabilities =
        ref.watch(serverVersionProvider).value?.capabilities ??
            const <String>[];
    final name = widget.initialContainer?.name ?? widget.containerId;

    return DefaultTabController(
      length: 2,
      child: Scaffold(
        appBar: AppBar(
          title: Text(name),
          bottom: TabBar(
            tabs: [
              Tab(text: l10n.detailOverviewTab),
              Tab(text: l10n.detailInspectTab),
            ],
          ),
        ),
        body: TabBarView(
          children: [
            _OverviewTab(
              container: widget.initialContainer,
              containerId: widget.containerId,
              state: _state,
              capabilities: capabilities,
              busy: _dispatching,
              onDispatch: _dispatch,
            ),
            _InspectTab(containerId: widget.containerId),
          ],
        ),
      ),
    );
  }
}

class _OverviewTab extends StatelessWidget {
  const _OverviewTab({
    required this.container,
    required this.containerId,
    required this.state,
    required this.capabilities,
    required this.busy,
    required this.onDispatch,
  });

  final ContainerInfo? container;
  final String containerId;
  final String state;
  final List<String> capabilities;
  final bool busy;
  final void Function(String action, String? engine) onDispatch;

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final info = container;

    return ListView(
      padding: const EdgeInsets.all(16),
      children: [
        ActionButtons(
          containerId: containerId,
          containerName: info?.name ?? containerId,
          state: state,
          capabilities: capabilities,
          busy: busy,
          onDispatch: (action) => onDispatch(action, info?.engine),
        ),
        const SizedBox(height: 8),
        Align(
          alignment: Alignment.centerRight,
          child: TextButton.icon(
            onPressed: () => openLogs(
              context,
              id: containerId,
              name: info?.name ?? containerId,
              engine: info?.engine,
            ),
            icon: const Icon(Icons.article_outlined),
            label: Text(l10n.logsTitle),
          ),
        ),
        const SizedBox(height: 16),
        Card(
          margin: EdgeInsets.zero,
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(
              children: [
                Row(
                  children: [
                    StatusDot(state: state),
                    const SizedBox(width: 8),
                    Expanded(child: Text(state.isEmpty ? '-' : state)),
                  ],
                ),
                const Divider(height: 24),
                _Row(label: l10n.fieldId, value: containerId),
                _Row(label: l10n.fieldName, value: info?.name ?? ''),
                _Row(label: l10n.fieldImage, value: info?.image ?? ''),
                _Row(label: l10n.fieldStatus, value: info?.status ?? ''),
                _Row(label: l10n.fieldEngine, value: info?.engine ?? ''),
                _Row(
                    label: l10n.fieldCreated,
                    value: formatDateTime(info?.created)),
              ],
            ),
          ),
        ),
        if (info?.ports != null) ...[
          const SizedBox(height: 16),
          Card(
            margin: EdgeInsets.zero,
            child: Padding(
              padding: const EdgeInsets.all(16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(l10n.fieldPorts,
                      style: Theme.of(context).textTheme.titleSmall),
                  const SizedBox(height: 8),
                  SelectableText(renderPorts(info?.ports),
                      style: Theme.of(context).textTheme.bodySmall),
                ],
              ),
            ),
          ),
        ],
      ],
    );
  }
}

class _InspectTab extends ConsumerWidget {
  const _InspectTab({required this.containerId});

  final String containerId;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final l10n = context.l10n;
    final inspectAsync =
        ref.watch(containerInspectProvider(containerId));

    return Column(
      children: [
        Row(
          mainAxisAlignment: MainAxisAlignment.end,
          children: [
            IconButton(
              tooltip: l10n.inspectRefreshTooltip,
              icon: const Icon(Icons.refresh),
              onPressed: () =>
                  ref.invalidate(containerInspectProvider(containerId)),
            ),
          ],
        ),
        Expanded(
          child: inspectAsync.when(
            loading: () => const Center(child: CircularProgressIndicator()),
            error: (error, _) => ListView(
              padding: const EdgeInsets.all(16),
              children: [SelectableText('$error')],
            ),
            data: (result) {
              final pretty = prettyJson(result.output);
              if (pretty.isEmpty) {
                return EmptyState(
                  icon: Icons.data_object_outlined,
                  title: l10n.inspectEmptyTitle,
                  explanation: l10n.inspectEmpty,
                  actionLabel: l10n.retryLabel,
                  onAction: () =>
                      ref.invalidate(containerInspectProvider(containerId)),
                );
              }
              return SelectionArea(
                child: ListView(
                  padding: const EdgeInsets.fromLTRB(16, 0, 16, 16),
                  children: [
                    SelectableText(
                      pretty,
                      style: const TextStyle(
                          fontFamily: 'monospace', fontSize: 12),
                    ),
                  ],
                ),
              );
            },
          ),
        ),
      ],
    );
  }
}

class _Row extends StatelessWidget {
  const _Row({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 6),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          SizedBox(
            width: 96,
            child: Text(label, style: Theme.of(context).textTheme.bodySmall),
          ),
          Expanded(
            child: SelectableText(
              value.isEmpty ? context.l10n.valueNotReported : value,
              style: Theme.of(context).textTheme.bodyMedium,
            ),
          ),
        ],
      ),
    );
  }
}
