import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/auth/auth_state.dart';
import 'package:lazypod_mobile/core/auth/token_store.dart';
import 'package:lazypod_mobile/core/models/models.dart';
import 'package:lazypod_mobile/core/providers/providers.dart';
import 'package:lazypod_mobile/features/servers/settings_screen.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';

ServerVersion _fakeVersion() => const ServerVersion(
      name: 'lazypod-server',
      version: '9.9.9',
      apiVersion: 'v1',
      capabilities: ['actions'],
    );

void main() {
  testWidgets('attribution tile opens About dialog with PyCentric legalese',
      (tester) async {
    final auth = AuthState(MemoryTokenStore());
    await auth.load();

    await tester.pumpWidget(
      ProviderScope(
        overrides: [
          authStateProvider.overrideWithValue(auth),
          serverVersionProvider.overrideWith((ref) async => _fakeVersion()),
        ],
        child: MaterialApp(
          localizationsDelegates: const [
            AppLocalizations.delegate,
            GlobalMaterialLocalizations.delegate,
            GlobalWidgetsLocalizations.delegate,
            GlobalCupertinoLocalizations.delegate,
          ],
          supportedLocales: AppLocalizations.supportedLocales,
          home: const SettingsScreen(),
        ),
      ),
    );
    await tester.pumpAndSettle();

    // Footer tile sits below the fold of the settings list.
    final tile = find.byKey(const ValueKey('about-attribution-tile'));
    await tester.dragUntilVisible(
      tile,
      find.byType(ListView),
      const Offset(0, -200),
    );
    expect(find.text('Built by PyCentric'), findsOneWidget);

    await tester.tap(tile);
    await tester.pumpAndSettle();

    expect(find.byType(AboutDialog), findsOneWidget);
    // Legalese lives in the dialog; the tile subtitle shows the same
    // string, so scope the assertion to the dialog.
    expect(
      find.descendant(
        of: find.byType(AboutDialog),
        matching: find.text('Copyright PyCentric'),
      ),
      findsOneWidget,
    );
  });
}
