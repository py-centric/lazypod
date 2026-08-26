import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/api/api_client.dart';
import 'package:lazypod_mobile/core/models/models.dart';
import 'package:lazypod_mobile/core/providers/providers.dart';
import 'package:lazypod_mobile/features/logs/log_viewer_screen.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';

/// ApiClient double whose logs responses (and call count) the test drives.
class _LogsApi implements ApiClient {
  _LogsApi(this.initialLines);

  late List<String> lines = initialLines;
  final List<String> initialLines;
  int logsCalls = 0;

  @override
  Future<LogPage> logs(String id, {String? engine, int tail = 200}) async {
    logsCalls += 1;
    return LogPage(logs: lines);
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

Future<void> _pumpViewer(
  WidgetTester tester,
  ApiClient api, {
  bool disableAnimations = false,
}) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [apiClientProvider.overrideWithValue(api)],
      child: MediaQuery(
        data: MediaQueryData(disableAnimations: disableAnimations),
        child: MaterialApp(
          localizationsDelegates: const [
            AppLocalizations.delegate,
            GlobalMaterialLocalizations.delegate,
            GlobalWidgetsLocalizations.delegate,
            GlobalCupertinoLocalizations.delegate,
          ],
          supportedLocales: AppLocalizations.supportedLocales,
          home: LogViewerScreen(containerId: 'c1', engine: 'podman'),
        ),
      ),
    ),
  );
  // Initial load future resolves.
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('follow mode appends fresh lines on the 2s poll cadence',
      (tester) async {
    final api = _LogsApi(['line-1', 'line-2']);
    await _pumpViewer(tester, api);

    expect(find.text('line-1'), findsOneWidget);
    expect(find.text('line-2'), findsOneWidget);
    final callsAfterInitial = api.logsCalls;
    expect(callsAfterInitial, greaterThanOrEqualTo(1));

    // Server produced one more line; the next tick must surface it.
    api.lines = ['line-1', 'line-2', 'line-3'];
    await tester.pump(const Duration(seconds: 2));
    await tester.pumpAndSettle();

    expect(find.text('line-3'), findsOneWidget);
    expect(api.logsCalls, greaterThan(callsAfterInitial),
        reason: 'follow mode polls the logs endpoint');
  });

  testWidgets('pausing follow stops polling until re-enabled via chip',
      (tester) async {
    final api = _LogsApi(['a', 'b']);
    await _pumpViewer(tester, api);
    final callsBaseline = api.logsCalls;

    // Tap the appBar toggle to pause follow (the bottom-anchor icon is
    // shown while following).
    await tester.tap(
      find.byIcon(Icons.vertical_align_bottom),
      warnIfMissed: false,
    );
    await tester.pump();

    api.lines = ['a', 'b', 'c'];
    await tester.pump(const Duration(seconds: 6));
    await tester.pumpAndSettle();
    final callsWhilePaused = api.logsCalls;

    expect(find.text('c'), findsNothing,
        reason: 'paused follow never polls');
    expect(callsWhilePaused, callsBaseline);

    // The re-enable chip appears and restores live tailing.
    expect(find.text('Resume live tail'), findsOneWidget);
    await tester.tap(find.text('Resume live tail'));
    await tester.pumpAndSettle();

    expect(find.text('c'), findsOneWidget,
        reason: 're-enabling fires an immediate refresh');
  });

  testWidgets('manual scroll-up disables follow and shows the chip',
      (tester) async {
    final manyLines =
        List<String>.generate(60, (i) => 'row-${i.toString().padLeft(3, '0')}');
    final api = _LogsApi(manyLines);
    await _pumpViewer(tester, api);

    // Fling towards older lines (content moves down): follow must pause.
    await tester.fling(find.text('row-050'), const Offset(0, 400), 2000);
    await tester.pumpAndSettle();

    expect(find.text('Resume live tail'), findsOneWidget);

    // Polling stopped while scrolled away.
    final calls = api.logsCalls;
    api.lines = [...manyLines, 'row-extra'];
    await tester.pump(const Duration(seconds: 4));
    await tester.pumpAndSettle();
    expect(api.logsCalls, calls);
  });

  testWidgets('disableAnimations switches stick-to-bottom to an instant jump',
      (tester) async {
    final lines = List.generate(80, (i) => 'log-$i');
    final api = _LogsApi(lines);
    await _pumpViewer(tester, api, disableAnimations: true);

    api.lines = [...lines, 'log-newest'];
    await tester.pump(const Duration(seconds: 2));
    await tester.pump(); // post-frame jump settles without animation timers
    await tester.pumpAndSettle();

    expect(find.text('log-newest'), findsOneWidget);
    // With animations disabled there is no animated scroll in flight; the
    // view is already pinned to the bottom extent.
    final scrollableFinder = find.byType(Scrollable).last;
    final position = tester.state<ScrollableState>(scrollableFinder).position;
    expect(position.pixels, position.maxScrollExtent);
  });

  testWidgets('follow keeps appending once output exceeds the tail window',
      (tester) async {
    // Regression: naive count-offset dedupe froze the view when total
    // output grew beyond the fixed fetch window, because every poll
    // returned exactly `tail` lines and nothing ever looked "fresh".
    var total = List<String>.generate(250, (i) => 'chatty-${i + 1}');
    final api = _TailAwareApi(total);
    await _pumpViewer(tester, api);

    // Initial load fetched the last 200 of 250; bottom-pinned view shows
    // the newest row.
    expect(find.text('chatty-250'), findsOneWidget);

    // Chatty container emits 60 more lines.
    total = [...total, ...List.generate(60, (i) => 'chatty-${251 + i}')];
    api.total = total;
    await tester.pump(const Duration(seconds: 2));
    await tester.pumpAndSettle();

    expect(find.text('chatty-310'), findsOneWidget,
        reason: 'newest line must appear while following');
    expect(api.logsCalls, greaterThanOrEqualTo(2),
        reason: 'follow tick fetched an enlarged overlap window');
  });
}

/// ApiClient double that honours the requested tail window like the real
/// engine CLI does, so suffix-alignment dedupe can be exercised.
class _TailAwareApi implements ApiClient {
  _TailAwareApi(this.total);

  List<String> total;
  int logsCalls = 0;

  @override
  Future<LogPage> logs(String id, {String? engine, int tail = 200}) async {
    logsCalls += 1;
    final window =
        total.length > tail ? total.sublist(total.length - tail) : total;
    return LogPage(logs: window);
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}
