import 'package:flutter/material.dart';

import '../../l10n/l10n.dart';

/// Start/stop controls for a container.
///
/// Rendered ONLY when the server's /version capabilities include "actions";
/// otherwise [actionsUnavailableNotice] is shown instead. Dispatch always
/// goes through a confirmation dialog first.
class ActionButtons extends StatelessWidget {
  const ActionButtons({
    super.key,
    required this.containerId,
    required this.containerName,
    required this.state,
    required this.capabilities,
    required this.busy,
    required this.onDispatch,
  });

  final String containerId;
  final String containerName;
  final String state;
  final List<String> capabilities;
  final bool busy;

  /// Performs POST /api/v1/{kind}/{id}/actions/{action} after confirmation.
  final void Function(String action) onDispatch;

  bool get _hasActionsCapability => capabilities.contains('actions');

  Future<void> _confirmAndDispatch(BuildContext context, String action) async {
    final l10n = context.l10n;
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialogContext) => AlertDialog(
        title: Text(action == 'start'
            ? l10n.confirmStartTitle
            : l10n.confirmStopTitle),
        content: Text(action == 'start'
            ? l10n.confirmStartBody(containerName)
            : l10n.confirmStopBody(containerName)),
        actions: [
          TextButton(
            onPressed: () => Navigator.of(dialogContext).pop(false),
            child: Text(l10n.cancelLabel),
          ),
          FilledButton(
            style: action == 'stop'
                ? FilledButton.styleFrom(
                    backgroundColor: Theme.of(dialogContext).colorScheme.error,
                  )
                : null,
            onPressed: () => Navigator.of(dialogContext).pop(true),
            child: Text(l10n.confirmLabel),
          ),
        ],
      ),
    );
    if (confirmed ?? false) {
      onDispatch(action);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    if (!_hasActionsCapability) {
      return Card(
        margin: EdgeInsets.zero,
        color: Theme.of(context).colorScheme.surfaceContainerHighest,
        child: Padding(
          padding: const EdgeInsets.all(12),
          child: Row(
            children: [
              Icon(Icons.info_outline,
                  size: 20, color: Theme.of(context).colorScheme.primary),
              const SizedBox(width: 8),
              Expanded(child: Text(l10n.actionsUnavailableNotice)),
            ],
          ),
        ),
      );
    }

    final isRunning = state == 'running';
    return Row(
      children: [
        if (isRunning)
          Expanded(
            child: OutlinedButton.icon(
              onPressed: busy ? null : () => _confirmAndDispatch(context, 'stop'),
              icon: busy
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2))
                  : const Icon(Icons.stop_circle_outlined),
              label: Text(l10n.stopAction),
            ),
          )
        else
          Expanded(
            child: FilledButton.icon(
              onPressed: busy ? null : () => _confirmAndDispatch(context, 'start'),
              icon: busy
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2))
                  : const Icon(Icons.play_circle_outline),
              label: Text(l10n.startAction),
            ),
          ),
      ],
    );
  }
}
