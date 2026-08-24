import 'package:flutter/material.dart';

/// Shared empty-state placeholder: icon, title, optional explanation and
/// an optional primary call-to-action button.
///
/// Strings are injected by the caller from the localization bundle; this
/// widget never hardcodes user-facing text.
class EmptyState extends StatelessWidget {
  const EmptyState({
    super.key,
    required this.icon,
    required this.title,
    this.explanation,
    this.actionLabel,
    this.onAction,
  });

  /// Large muted glyph representing the empty context.
  final IconData icon;

  /// Short headline, e.g. "No containers found".
  final String title;

  /// Longer explanation of why the view is empty and what to do next.
  final String? explanation;

  /// Label of the primary CTA button; omit together with [onAction] when
  /// no recovery action makes sense.
  final String? actionLabel;

  /// Invoked when the primary CTA is pressed (e.g. refresh the source).
  final VoidCallback? onAction;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final colorScheme = theme.colorScheme;
    return Center(
      child: Padding(
        padding: const EdgeInsets.all(32),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(icon, size: 48, color: colorScheme.outline),
            const SizedBox(height: 12),
            Text(
              title,
              textAlign: TextAlign.center,
              style: theme.textTheme.titleMedium,
            ),
            if (explanation != null) ...[
              const SizedBox(height: 8),
              Text(
                explanation!,
                textAlign: TextAlign.center,
                style: theme.textTheme.bodySmall,
              ),
            ],
            if (actionLabel != null && onAction != null) ...[
              const SizedBox(height: 16),
              // 48x48dp minimum touch target per the accessibility gate.
              FilledButton(
                style: FilledButton.styleFrom(
                  minimumSize: const Size(48, 48),
                ),
                onPressed: onAction,
                child: Text(actionLabel!),
              ),
            ],
          ],
        ),
      ),
    );
  }
}
