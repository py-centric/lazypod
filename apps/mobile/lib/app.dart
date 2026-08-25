import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:go_router/go_router.dart';

import 'core/providers/live_sync.dart';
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
  void didChangeDependencies() {
    super.didChangeDependencies();
    // Built once credentials are loaded (main() awaits AuthState.load()
    // before the first frame) and reused afterwards so re-pairing never
    // recreates the router mid-session.
    _router ??= buildAppRouter(ref.read(authStateProvider));
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    switch (state) {
      case AppLifecycleState.resumed:
        final auth = ref.read(authStateProvider);
        if (!auth.isPaired) return;
        ref.read(pollingAlertServiceProvider).start();
        // Ensure the event stream is connected and heal the background
        // gap with exactly one REST refetch.
        unawaited(
          ref.read(connectionControllerProvider.notifier).resume(),
        );
      case AppLifecycleState.paused:
      case AppLifecycleState.detached:
        // Close the socket cleanly while suspended; providers keep their
        // cached state for instant re-render on return.
        unawaited(ref.read(connectionControllerProvider.notifier).pause());
      case AppLifecycleState.inactive:
      case AppLifecycleState.hidden:
        // Transient states (app switcher, permission dialogs): hold the
        // current connection instead of churning it.
        break;
    }
  }

  @override
  Widget build(BuildContext context) {
    final router = _router!;
    // Kick the live stream once per configuration change; start() is
    // idempotent, and post-frame keeps provider mutation out of build.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      if (ref.read(authStateProvider).isPaired) {
        unawaited(ref.read(connectionControllerProvider.notifier).start());
      }
    });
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
