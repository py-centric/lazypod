import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import 'core/alerts/polling_alert_service.dart';
import 'core/providers/providers.dart';
import 'core/router/app_router.dart';
import 'l10n/generated/app_localizations.dart';

/// Root widget: wires the router, Material 3 themes (light / dark / high
/// contrast) and localization delegates.
class LazyPodApp extends ConsumerStatefulWidget {
  const LazyPodApp({super.key});

  @override
  ConsumerState<LazyPodApp> createState() => _LazyPodAppState();
}

class _LazyPodAppState extends ConsumerState<LazyPodApp>
    with WidgetsBindingObserver {
  GoRouter? _router;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed) return;
    final auth = ref.read(authStateProvider);
    if (auth.isPaired) {
      ref.read(pollingAlertServiceProvider).start();
    }
  }

  @override
  Widget build(BuildContext context) {
    final router = _router!;
    return MaterialApp.router(
      title: 'LazyPod',
      debugShowCheckedModeBanner: false,
      routerConfig: router,
      localizationsDelegates: const [
        AppLocalizations.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
      ],
      supportedLocales: AppLocalizations.supportedLocales,
      theme: _buildTheme(Brightness.light, highContrast: false),
      darkTheme: _buildTheme(Brightness.dark, highContrast: false),
      highContrastTheme: _buildTheme(Brightness.light, highContrast: true),
      highContrastDarkTheme: _buildTheme(Brightness.dark, highContrast: true),
    );
  }

  ThemeData _buildTheme(Brightness brightness, {required bool highContrast}) {
    final scheme = ColorScheme.fromSeed(
      seedColor: const Color(0xFF2563EB),
      brightness: brightness,
      contrastLevel: highContrast ? 1.0 : 0.0,
    );

    final buttonShape = RoundedRectangleBorder(borderRadius: BorderRadius.circular(12));

    return ThemeData(
      colorScheme: scheme,
      useMaterial3: true,
      visualDensity: VisualDensity.comfortable,
      filledButtonTheme: FilledButtonThemeData(
        style: FilledButton.styleFrom(
          minimumSize: const Size(48, 48), // G3: minimum touch target.
          shape: buttonShape,
        ),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: OutlinedButton.styleFrom(minimumSize: const Size(48, 48), shape: buttonShape),
      ),
      textButtonTheme: TextButtonThemeData(
        style: TextButton.styleFrom(minimumSize: const Size(48, 48)),
      ),
      inputDecorationTheme: const InputDecorationTheme(
        border: OutlineInputBorder(),
      ),
    );
  }
}
