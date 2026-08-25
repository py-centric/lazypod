import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/providers/live_sync.dart';
import '../../core/providers/providers.dart';
import '../../l10n/l10n.dart';

/// Connection-health banner rendered as a full-width Material banner above
/// the screen content.
///
/// Two signal sources combine, with offline taking priority:
/// - [connectivityStatusProvider]: no usable network interface means the
///   red offline banner regardless of socket state.
/// - [connectionControllerProvider]: while the event stream is open a slim
///   green "Live" badge confirms real-time delivery; while the controller
///   is reconnecting an amber cached-data notice replaces it. When the
///   controller is idle or still connecting, the banner stays hidden and
///   screens keep serving cached data with stale markers underneath.
class ConnectionBanner extends ConsumerWidget {
  const ConnectionBanner({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final status = ref.watch(connectionControllerProvider);
    final connectivity = ref.watch(connectivityStatusProvider);
    final results = connectivity.value;
    if (results != null && isOffline(results)) {
      return _Banner(
        icon: Icons.wifi_off_outlined,
        text: context.l10n.offlineBanner,
        container: Theme.of(context).colorScheme.errorContainer,
        foreground: Theme.of(context).colorScheme.onErrorContainer,
      );
    }
    switch (status) {
      case LiveConnectionStatus.live:
        return _Banner(
          icon: Icons.sensors_rounded,
          text: context.l10n.liveBadge,
          container: Theme.of(context).colorScheme.primaryContainer,
          foreground: Theme.of(context).colorScheme.onPrimaryContainer,
          compact: true,
        );
      case LiveConnectionStatus.reconnecting:
        return _Banner(
          icon: Icons.cloud_sync_outlined,
          text: context.l10n.reconnectBanner,
          container: Theme.of(context).colorScheme.tertiaryContainer,
          foreground: Theme.of(context).colorScheme.onTertiaryContainer,
        );
      case LiveConnectionStatus.idle:
      case LiveConnectionStatus.connecting:
        return const SizedBox.shrink();
    }
  }
}

/// Single-row banner body shared by every state variant.
class _Banner extends StatelessWidget {
  const _Banner({
    required this.icon,
    required this.text,
    required this.container,
    required this.foreground,
    this.compact = false,
  });

  final IconData icon;
  final String text;
  final Color container;
  final Color foreground;

  /// Slimmer vertical padding for the persistent "Live" badge so it reads
  /// as status rather than as a warning.
  final bool compact;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: container,
      child: Padding(
        padding: EdgeInsets.symmetric(horizontal: 16, vertical: compact ? 6 : 12),
        child: Row(
          children: [
            Icon(icon, size: 18, color: foreground),
            const SizedBox(width: 8),
            Expanded(
              child: Text(text, style: TextStyle(color: foreground)),
            ),
          ],
        ),
      ),
    );
  }
}
