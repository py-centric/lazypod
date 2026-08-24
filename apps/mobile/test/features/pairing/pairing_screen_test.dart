import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/api/api_client.dart';
import 'package:lazypod_mobile/core/auth/auth_state.dart';
import 'package:lazypod_mobile/core/auth/token_store.dart';
import 'package:lazypod_mobile/core/models/models.dart';
import 'package:lazypod_mobile/features/pairing/pairing_screen.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';

ServerVersion _fakeVersion() => const ServerVersion(
      name: 'lazypod-server',
      version: '9.9.9',
      apiVersion: 'v1',
      capabilities: ['actions'],
    );

Future<void> _pumpPairing(
  WidgetTester tester, {
  required AuthState auth,
  required Future<ServerVersion> Function(Uri, String) verify,
  VoidCallback? onSuccess,
}) async {
  await tester.pumpWidget(
    MaterialApp(
      localizationsDelegates: const [
        AppLocalizations.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
      ],
      supportedLocales: AppLocalizations.supportedLocales,
      home: PairingScreen(
        auth: auth,
        verifyOverride: verify,
        onSuccess: onSuccess,
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('rejects invalid URL and missing token without verifying',
      (tester) async {
    var verifyCalls = 0;
    final store = MemoryTokenStore();
    final auth = AuthState(store);
    await auth.load();

    await _pumpPairing(tester, auth: auth, verify: (uri, token) async {
      verifyCalls++;
      return _fakeVersion();
    });

    // ftp scheme is rejected even though bare hosts get http:// prepended.
    await tester.enterText(find.byType(TextFormField).at(0), 'ftp://example.com');
    await tester.enterText(find.byType(TextFormField).at(1), '');
    await tester.pump();

    await tester.tap(find.widgetWithText(FilledButton, 'Verify and connect'));
    await tester.pumpAndSettle();

    expect(find.textContaining('valid http(s)'), findsAtLeastNWidgets(1));
    expect(find.textContaining('API token'), findsWidgets);
    expect(verifyCalls, 0);
    expect(auth.isPaired, isFalse);
    expect(store.values, isEmpty);
  });

  testWidgets('verifies and persists credentials on success',
      (tester) async {
    Uri? seenUri;
    String? seenToken;
    var successCalls = 0;
    final store = MemoryTokenStore();
    final auth = AuthState(store);
    await auth.load();

    await _pumpPairing(
      tester,
      auth: auth,
      onSuccess: () => successCalls++,
      verify: (uri, token) async {
        seenUri = uri;
        seenToken = token;
        return _fakeVersion();
      },
    );

    await tester.enterText(
        find.byType(TextFormField).at(0), 'http://192.168.1.50:8080');
    await tester.enterText(find.byType(TextFormField).at(1), 'secret-token');
    await tester.pump();

    await tester.tap(find.widgetWithText(FilledButton, 'Verify and connect'));
    await tester.pumpAndSettle();

    expect(seenUri, Uri.parse('http://192.168.1.50:8080'));
    expect(seenToken, 'secret-token');
    expect(successCalls, 1);
    expect(auth.isPaired, isTrue);
    expect(await store.readToken(), 'secret-token');
    expect(await store.readServerUrl(), 'http://192.168.1.50:8080');

    // Success feedback is localized.
    expect(find.textContaining('Connected to lazypod-server'),
        findsOneWidget);
  });

  testWidgets('shows failure banner when verification throws', (tester) async {
    final store = MemoryTokenStore();
    final auth = AuthState(store);
    await auth.load();

    await _pumpPairing(tester, auth: auth, verify: (uri, token) async {
      throw const ApiException(
        code: 'internal',
        message: 'boom',
        requestId: 'req_9',
        statusCode: 500,
      );
    });

    await tester.enterText(
        find.byType(TextFormField).at(0), 'https://lazypod.local:8443');
    await tester.enterText(find.byType(TextFormField).at(1), 'tok');
    await tester.pump();

    await tester.tap(find.widgetWithText(FilledButton, 'Verify and connect'));
    await tester.pumpAndSettle();

    expect(find.textContaining('Verification failed'), findsOneWidget);
    expect(auth.isPaired, isFalse);
    expect(store.values, isEmpty);
  });
}
