import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../core/providers/providers.dart';
import '../../l10n/generated/app_localizations.dart';
import '../../l10n/l10n.dart';
import '../widgets/connection_banner.dart';
import '../widgets/empty_state.dart';

/// Virtualized log tail view over GET /api/v1/containers/{id}/logs?tail=N
/// with a real follow mode.
///
/// Follow behaviour:
/// - While enabled AND the app is foregrounded, the endpoint re-polls every
///   [followPollInterval]; freshly appended lines extend the buffer with a
///   count-offset dedupe (lines already shown occupy the head of each tail
///   window).
/// - Auto-scroll sticks to the newest line unless the user scrolled up;
///   manual scroll-up pauses follow and surfaces a re-enable chip. Scroll
///   animation honours MediaQuery disableAnimations (accessibility).
/// - Backgrounding pauses polling via WidgetsBindingObserver; resuming
///   restores it without losing the buffered tail.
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

class _LogViewerScreenState extends ConsumerState<LogViewerScreen>
    with WidgetsBindingObserver {
  static const int defaultTail = 200;

  /// Cadence of the follow-mode refresh loop.
  static const Duration followPollInterval = Duration(seconds: 2);

  /// Upper bound for the in-memory buffer so an endless chatty container
  /// cannot grow the list unbounded.
  static const int maxBufferedLines = 2000;

  bool _follow = true;
  bool _foreground = true;
  bool _initialLoading = true;
  bool _pollInFlight = false;
  Object? _error;
  List<String> _lines = const <String>[];
  Timer? _pollTimer;
  final ScrollController _scrollController = ScrollController();

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _loadInitial();
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    _scrollController.dispose();
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    // Only a resumed application polls; paused/hidden/inactive suspend
    // the timer so backgrounded devices stop hammering the server.
    setState(() => _foreground = state == AppLifecycleState.resumed);
    _syncPollTimer();
  }

  bool get _shouldPoll => _follow && _foreground;

  /// Starts or stops the periodic poll to match the current mode.
  void _syncPollTimer() {
    if (_shouldPoll && !_initialLoading && _error == null) {
      _pollTimer ??= Timer.periodic(followPollInterval, (_) => _pollTick());
    } else {
      _pollTimer?.cancel();
      _pollTimer = null;
    }
  }

  Future<void> _loadInitial() async {
    setState(() {
      _initialLoading = true;
      _error = null;
    });
    try {
      final page = await ref
          .read(apiClientProvider)
          .logs(widget.containerId, engine: widget.engine, tail: defaultTail);
      if (!mounted) return;
      setState(() => _lines = page.logs);
      if (_follow) _stickToBottom();
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error);
    } finally {
      if (mounted) {
        setState(() => _initialLoading = false);
        _syncPollTimer();
      }
    }
  }

  /// One follow-mode refresh: fetches a window sized to overlap the buffer
  /// and appends only lines after the last known line (suffix alignment).
  ///
  /// A fixed-size tail cannot be count-deduped: once total output exceeds
  /// the window, every fetch is exactly `tail` long and naive offsets would
  /// freeze the view on chatty containers. We therefore request a window
  /// one batch larger than the buffer, locate the previous last line, and
  /// append whatever follows it; a missing anchor means rotation/truncation
  /// and the buffer is replaced wholesale.
  Future<void> _pollTick() async {
    if (_pollInFlight || !mounted || !_shouldPoll) return;
    _pollInFlight = true;
    try {
      const pollBatch = 50;
      final requestedTail =
          (_lines.isEmpty ? defaultTail : _lines.length + pollBatch)
              .clamp(defaultTail, maxBufferedLines + pollBatch);
      final page = await ref
          .read(apiClientProvider)
          .logs(widget.containerId, engine: widget.engine,
                tail: requestedTail);
      if (!mounted) return;
      final fresh = page.logs;
      List<String> addition;
      if (_lines.isEmpty) {
        addition = fresh;
      } else {
        final anchor = _lines.last;
        final idx = fresh.lastIndexOf(anchor);
        if (idx < 0) {
          // Anchor gone: log rotated or was truncated server-side.
          addition = fresh;
        } else {
          addition = fresh.sublist(idx + 1);
        }
      }
      if (addition.isEmpty) return;
      setState(() {
        var merged = [..._lines, ...addition];
        if (merged.length > maxBufferedLines) {
          merged = merged.sublist(merged.length - maxBufferedLines);
        }
        _lines = merged;
      });
      if (_follow) _stickToBottom();
    } catch (_) {
      // Transient failure: keep the current buffer; the next tick retries.
    } finally {
      _pollInFlight = false;
    }
  }

  void _toggleFollow() {
    setState(() => _follow = !_follow);
    if (_follow) {
      _syncPollTimer();
      unawaited(_pollTick());
      _stickToBottom();
    } else {
      _syncPollTimer();
    }
  }

  void _resumeFollow() {
    setState(() => _follow = true);
    _syncPollTimer();
    unawaited(_pollTick());
    _stickToBottom();
  }

  void _handleUserScroll(UserScrollNotification notification) {
    // Scrolling away from the bottom is an explicit pause request; the
    // chip brings live following back.
    if (!_follow) return;
    if (notification.direction == ScrollDirection.forward &&
        notification.metrics.extentBefore > 0) {
      setState(() => _follow = false);
      _syncPollTimer();
    }
  }

  /// Jumps (or animates, unless animations are disabled) to the newest
  /// line after the frame with the new content has been laid out.
  void _stickToBottom() {
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || !_scrollController.hasClients) return;
      final target = _scrollController.position.maxScrollExtent;
      if (MediaQuery.disableAnimationsOf(context)) {
        _scrollController.jumpTo(target);
      } else {
        _scrollController.animateTo(
          target,
          duration: const Duration(milliseconds: 250),
          curve: Curves.easeOutCubic,
        );
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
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
            onPressed: _toggleFollow,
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
              l10n.logsTailCount(defaultTail),
              style: Theme.of(context).textTheme.bodySmall,
            ),
          ),
          Expanded(child: _buildBody(context, l10n)),
        ],
      ),
    );
  }

  Widget _buildBody(BuildContext context, AppLocalizations l10n) {
    if (_initialLoading) {
      return const Center(child: CircularProgressIndicator());
    }
    if (_error != null) {
      return _ErrorRetryView(
        detail: '$_error',
        onRetry: _loadInitial,
      );
    }
    if (_lines.isEmpty) {
      return EmptyState(
        icon: Icons.article_outlined,
        title: l10n.logsEmptyTitle,
        explanation: l10n.logsEmpty,
        actionLabel: l10n.retryLabel,
        onAction: _loadInitial,
      );
    }
    return Stack(
      children: [
        NotificationListener<UserScrollNotification>(
          onNotification: (notification) {
            _handleUserScroll(notification);
            return false;
          },
          child: SelectionArea(
            child: ListView.builder(
              controller: _scrollController,
              padding: const EdgeInsets.all(16),
              itemCount: _lines.length,
              itemBuilder: (context, index) {
                return Text(
                  _lines[index],
                  style: const TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 12.5,
                    height: 1.35,
                  ),
                );
              },
            ),
          ),
        ),
        if (!_follow)
          Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 16),
              // 48dp minimum touch target per the accessibility gate.
              child: FilledButton.tonalIcon(
                style: FilledButton.styleFrom(
                  minimumSize: const Size(48, 48),
                ),
                onPressed: _resumeFollow,
                icon: const Icon(Icons.vertical_align_bottom),
                label: Text(l10n.logsFollowResumeChip),
              ),
            ),
          ),
      ],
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
