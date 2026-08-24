import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/api/api_client.dart';
import 'package:lazypod_mobile/core/models/models.dart';
import 'package:lazypod_mobile/core/providers/providers.dart';
import 'package:lazypod_mobile/features/containers/container_detail_screen.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';

/// Captures action dispatches; every other ApiClient member is out of
/// scope for this test and fails loudly via noSuchMethod.
class _CapturingApi implements ApiClient {
  String? kind;
  String? id;
  String? action;
  String? engine;

  @override
  Future<void> dispatchAction(
    String kind,
    String id,
    String action, {
    required String engine,
  }) async {
    this.kind = kind;
    this.id = id;
    this.action = action;
    this.engine = engine;
  }

  @override
  dynamic noSuchMethod(Invocation invocation) => super.noSuchMethod(invocation);
}

ServerVersion _versionWithActions() => const ServerVersion(
      name: 'lazypod-server',
      version: '9.9.9',
      apiVersion: 'v1',
      capabilities: ['actions'],
    );

Future<void> _pumpDetail(
  WidgetTester tester,
  _CapturingApi api, {
  String state = 'exited',
}) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        apiClientProvider.overrideWithValue(api),
        serverVersionProvider.overrideWith((ref) async => _versionWithActions()),
      ],
      child: MaterialApp(
        localizationsDelegates: const [
          AppLocalizations.delegate,
          GlobalMaterialLocalizations.delegate,
          GlobalWidgetsLocalizations.delegate,
          GlobalCupertinoLocalizations.delegate,
        ],
        supportedLocales: AppLocalizations.supportedLocales,
        home: ContainerDetailScreen(
          containerId: 'c1',
          initialContainer: ContainerInfo(
            id: 'c1',
            name: 'web',
            image: 'nginx:latest',
            state: state,
            status: '',
            engine: 'podman',
          ),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  testWidgets('start dispatch forwards the container engine parameter',
      (tester) async {
    final api = _CapturingApi();
    await _pumpDetail(tester, api);

    // Stopped container renders the Start CTA; confirm the dialog.
    await tester.tap(find.widgetWithText(FilledButton, 'Start'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Confirm'));
    await tester.pumpAndSettle();

    expect(api.kind, 'containers');
    expect(api.id, 'c1');
    expect(api.action, 'start');
    // The server rejects unknown engines: the detail's engine must ride
    // along as a query parameter on the POST.
    expect(api.engine, 'podman');
  });

  testWidgets('stop dispatch forwards the container engine parameter',
      (tester) async {
    final api = _CapturingApi();
    await _pumpDetail(tester, api, state: 'running');

    // Running container renders the Stop CTA; confirm the dialog.
    await tester.tap(find.widgetWithText(OutlinedButton, 'Stop'));
    await tester.pumpAndSettle();
    await tester.tap(find.widgetWithText(FilledButton, 'Confirm'));
    await tester.pumpAndSettle();

    expect(api.action, 'stop');
    expect(api.engine, 'podman');
  });
}
