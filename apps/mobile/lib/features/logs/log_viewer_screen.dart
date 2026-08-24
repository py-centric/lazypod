import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/providers/providers.dart';
import '../../l10n/l10n.dart';
import '../widgets/connection_banner.dart';
import '../widgets/empty_state.dart';

/// Virtualized log tail view (ListView.builder over GET
/// /api/v1/containers/{id}/logs?tail=N) with a follow toggle.
///
/// Follow mode sticks to the newest line on rebuilds. Live streaming via the
/// WebSocket scaffold (core/ws/stream_socket.dart) is intentionally left as
/// a stub until the server exposes a stream endpoint.
class LogViewerScreen extends ConsumerStatefulWidget {
  const LogViewerScreen({
    super.key,
    required this.containerId,
    this.engine,
    this.containerName,
  });

  final String containerId;
  final String? engine;
  final String? containerName;

  @override
  ConsumerState<LogViewerScreen> createState() => _LogViewerScreenState();
}

class _LogViewerScreenState extends ConsumerState<LogViewerScreen> {
  static const int _defaultTail = 200;

  bool _follow = true;
  final ScrollController _scrollController = ScrollController();

  @override
  void dispose() {
    _scrollController.dispose();
    super.dispose();
  }

  void _jumpToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_scrollController.hasClients && mounted) {
        _scrollController.jumpTo(_scrollController.position.maxScrollExtent);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final logsAsync = ref.watch(
      containerLogsProvider(
        widget.containerId,
        engine: widget.engine,
        tail: _defaultTail,
      ),
    );

    return Scaffold(
      appBar: AppBar(
        title: Text(l10n.logsTitle),
        actions: [
          IconButton(
            tooltip: _follow
                ? l10n.logsFollowOnTooltip
                : l10n.logsFollowOffTooltip,
            icon: Icon(_follow
                ? Icons.vertical_align_bottom
                : Icons.pause_circle_outline),
            onPressed: () {
              setState(() {
                _follow = !_follow;
                // TODO(ws): once StreamSocket is wired, follow also toggles
                // subscription of live frames appended below the fetched tail.
                if (_follow) _jumpToBottom();
              });
            },
          ),
        ],
      ),
      body: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const ConnectionBanner(),
          Padding(
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 4),
            child: Text(
              l10n.logsTailCount(_defaultTail),
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ),
          Expanded(
            child: logsAsync.when(
              loading: () => const Center(child: CircularProgressIndicator()),
              error: (error, _) => _ErrorRetryView(
                detail: '$error',
                onRetry: () => ref.invalidate(
                  containerLogsProvider(
                    widget.containerId,
                    engine: widget.engine,
                    tail: _defaultTail,
                  ),
                ),
              ),
              data: (page) {
                if (page.logs.isEmpty) {
                  return EmptyState(
                    icon: Icons.article_outlined,
                    title: l10n.logsEmptyTitle,
                    explanation: l10n.logsEmpty,
                    actionLabel: l10n.retryLabel,
                    onAction: () => ref.invalidate(
                      containerLogsProvider(
                        widget.containerId,
                        engine: widget.engine,
                        tail: _defaultTail,
                      ),
                    ),
                  );
                }
                if (_follow) _jumpToBottom();
                return SelectionArea(
                  child: ListView.builder(
                    controller: _scrollController,
                    padding: const EdgeInsets.all(16),
                    itemCount: page.logs.length,
                    itemBuilder: (context, index) {
                      return Text(
                        page.logs[index],
                        style: const TextStyle(
                          fontFamily: 'monospace',
                          fontSize: 12.5,
                          height: 1.35,
                        ),
                      );
                    },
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

/// In-place fetch failure card with a retry action; previously fetched
/// lines are gone only when the very first load fails.
class _ErrorRetryView extends StatelessWidget {
  const _ErrorRetryView({required this.detail, required this.onRetry});

  final String detail;
  final VoidCallback onRetry;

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
              Text(l10n.errorGeneric, textAlign: TextAlign.center),
              const SizedBox(height: 8),
              Text(detail,
                  textAlign: TextAlign.center,
                  style: Theme.of(context).textTheme.bodySmall),
              const SizedBox(height: 16),
              // 48x48dp minimum touch target per the accessibility gate.
              FilledButton.tonal(
                style: FilledButton.styleFrom(
                  minimumSize: const Size(48, 48),
                ),
                onPressed: onRetry,
                child: Text(l10n.retryLabel),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
