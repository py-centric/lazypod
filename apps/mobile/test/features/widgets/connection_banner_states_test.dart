import 'dart:async';

import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/providers/live_sync.dart';
import 'package:lazypod_mobile/core/providers/providers.dart';
import 'package:lazypod_mobile/features/widgets/connection_banner.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';

/// Controller double pinned to one status so the banner's mapping can be
/// exercised without any socket.
class _PinnedStatusController extends ConnectionController {
  _PinnedStatusController(this.pinned);

  final LiveConnectionStatus pinned;

  @override
  LiveConnectionStatus build() => pinned;
}

Widget _bannerHost() {
  return MaterialApp(
    localizationsDelegates: const [
      AppLocalizations.delegate,
      GlobalMaterialLocalizations.delegate,
      GlobalWidgetsLocalizations.delegate,
      GlobalCupertinoLocalizations.delegate,
    ],
    supportedLocales: AppLocalizations.supportedLocales,
    home: const Scaffold(
      body: Column(
        children: [
          ConnectionBanner(),
          Expanded(child: SizedBox()),
        ],
      ),
    ),
  );
}

Future<void> _pumpBanner(
  WidgetTester tester, {
  required LiveConnectionStatus status,
}) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        connectionControllerProvider.overrideWith(
          () => _PinnedStatusController(status),
        ),
      ],
      child: _bannerHost(),
    ),
  );
  await tester.pump();
}

void main() {
  testWidgets('live status renders a slim Live badge', (tester) async {
    await _pumpBanner(tester, status: LiveConnectionStatus.live);

    expect(find.text('Live'), findsOneWidget);
    expect(find.byIcon(Icons.sensors_rounded), findsOneWidget);
    // Offline notice must stay hidden while live.
    expect(find.text('Offline: showing cached data'), findsNothing);
  });

  testWidgets('reconnecting status surfaces cached-data notice',
      (tester) async {
    await _pumpBanner(tester, status: LiveConnectionStatus.reconnecting);

    expect(find.text('Connection interrupted: showing cached data'),
        findsOneWidget);
    expect(find.byIcon(Icons.cloud_sync_outlined), findsOneWidget);
  });

  testWidgets('idle controller keeps the banner hidden', (tester) async {
    await _pumpBanner(tester, status: LiveConnectionStatus.idle);

    expect(find.text('Live'), findsNothing);
    expect(
      find.text('Connection interrupted: showing cached data'),
      findsNothing,
    );
    expect(find.text('Offline: showing cached data'), findsNothing);
  });

  testWidgets('offline connectivity wins over everything else',
      (tester) async {
    final connectivity =
        StreamController<List<ConnectivityResult>>.broadcast();
    addTearDown(connectivity.close);

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          connectivityStatusProvider.overrideWith((ref) => connectivity.stream),
        ],
        child: _bannerHost(),
      ),
    );

    connectivity.add([ConnectivityResult.none]);
    await tester.pumpAndSettle();

    // Default controller stays idle in this harness; only the offline
    // banner shows.
    expect(find.text('Offline: showing cached data'), findsOneWidget);
  });
}
