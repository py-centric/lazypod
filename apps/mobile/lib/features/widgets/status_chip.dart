import 'package:flutter/material.dart';

import '../../l10n/l10n.dart';

/// Maps a container state string to the status color used across list,
/// detail and dashboard surfaces:
/// - running: green
/// - exited (and other terminal states): grey
/// - paused/restarting: amber
/// - dead or unknown: red/grey fallbacks.
Color statusColor(String state) {
  switch (state) {
    case 'running':
      return Colors.green.shade600;
    case 'paused':
      return Colors.amber.shade700;
    case 'restarting':
      return Colors.orange.shade600;
    case 'dead':
      return Colors.red.shade600;
    case 'exited':
    case 'created':
      return Colors.blueGrey;
    default:
      return Colors.grey;
  }
}

/// Small colored dot with an accessibility label describing the state.
class StatusDot extends StatelessWidget {
  const StatusDot({super.key, required this.state});

  final String state;

  @override
  Widget build(BuildContext context) {
    final label = context.l10n.statusDotSemantics(state);
    return Semantics(
      label: label,
      child: Container(
        width: 12,
        height: 12,
        decoration: BoxDecoration(
          color: statusColor(state),
          shape: BoxShape.circle,
        ),
      ),
    );
  }
}
