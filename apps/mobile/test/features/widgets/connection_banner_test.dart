import 'dart:async';

import 'package:connectivity_plus/connectivity_plus.dart';
import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/providers/providers.dart';
import 'package:lazypod_mobile/features/widgets/connection_banner.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';

void main() {
  late StreamController<List<ConnectivityResult>> events;

  setUp(() {
    events = StreamController<List<ConnectivityResult>>.broadcast();
  });

  tearDown(() async {
    await events.close();
  });

  Future<void> pumpBanner(WidgetTester tester) async {
    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          connectivityStatusProvider.overrideWith((ref) => events.stream),
        ],
        child: MaterialApp(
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
        ),
      ),
    );
    // First pump resolves the provider subscription; no connectivity event
    // has arrived yet, so the banner must stay hidden.
    await tester.pump();
  }

  testWidgets('hidden until an offline connectivity event arrives',
      (tester) async {
    await pumpBanner(tester);
    expect(find.text('Offline: showing cached data'), findsNothing);

    events.add([ConnectivityResult.none]);
    await tester.pumpAndSettle();

    expect(find.text('Offline: showing cached data'), findsOneWidget);
    expect(find.byIcon(Icons.wifi_off_outlined), findsOneWidget);
  });

  testWidgets('clears again once connectivity is restored', (tester) async {
    await pumpBanner(tester);

    events.add([ConnectivityResult.none]);
    await tester.pumpAndSettle();
    expect(find.text('Offline: showing cached data'), findsOneWidget);

    events.add([ConnectivityResult.wifi]);
    await tester.pumpAndSettle();
    expect(find.text('Offline: showing cached data'), findsNothing);
  });
}
