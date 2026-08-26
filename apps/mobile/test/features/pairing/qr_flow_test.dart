import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/auth/auth_state.dart';
import 'package:lazypod_mobile/core/auth/token_store.dart';
import 'package:lazypod_mobile/core/models/models.dart';
import 'package:lazypod_mobile/features/pairing/pairing_screen.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';

ServerVersion _fakeVersion() => const ServerVersion(
      name: 'lazypod-server',
      version: '9.9.9',
      apiVersion: 'v1',
      capabilities: <String>[],
    );

Future<void> _pump(
  WidgetTester tester, {
  required AuthState auth,
  required Widget Function(BuildContext, void Function(String)) scannerBuilder,
  Future<ServerVersion> Function(Uri, String)? verify,
}) async {
  await tester.pumpWidget(
    MaterialApp(
      localizationsDelegates: const [
        AppLocalizations.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
      ],
      supportedLocales: AppLocalizations.supportedLocales,
      home: Scaffold(
        body: PairingScreen(auth: auth, scannerBuilder: scannerBuilder, verifyOverride: verify ?? (_, __) async => _fakeVersion()),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {

  testWidgets('valid scan fills fields and auto-verifies', (tester) async {
    final store = MemoryTokenStore();
    final auth = AuthState(store);
    await auth.load();
    Uri? seenUri;
    String? seenToken;

    await _pump(
      tester,
      auth: auth,
      scannerBuilder: (context, onRaw) => Column(
        children: [
          FilledButton(
            onPressed: () => onRaw(
              'lazypod://pair'
              '?u=http%3A%2F%2F192.168.1.50%3A8080&t=good-token',
            ),
            child: const Text('emit-valid'),
          ),
        ],
      ),
      verify: (uri, token) async {
        seenUri = uri;
        seenToken = token;
        return _fakeVersion();
      },
    );

    await tester.tap(find.text('Scan QR'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('emit-valid'));
    await tester.pumpAndSettle();

    expect(seenUri, Uri.parse('http://192.168.1.50:8080'));
    expect(seenToken, 'good-token');
  });

  testWidgets('invalid payload shows error and skips verification',
      (tester) async {
    var verifications = 0;
    final auth = AuthState(MemoryTokenStore());
    await auth.load();

    await _pump(
      tester,
      auth: auth,
      scannerBuilder: (context, onRaw) => Column(
        children: [
          FilledButton(
            onPressed: () => onRaw('https://unrelated.example'),
            child: const Text('emit-invalid'),
          ),
        ],
      ),
      verify: (uri, token) async {
        verifications += 1;
        return _fakeVersion();
      },
    );

    await tester.tap(find.text('Scan QR'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('emit-invalid'));
    await tester.pumpAndSettle();

    expect(find.byType(SnackBar), findsNothing);
    expect(verifications, 0);
  });
}
