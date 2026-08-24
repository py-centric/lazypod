import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import 'app.dart';
import 'core/auth/auth_state.dart';
import 'core/auth/token_store.dart';
import 'core/providers/providers.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();

  // Load persisted credentials before the first frame so the router's
  // initial redirect (pairing vs dashboard) is correct immediately.
  final auth = AuthState(SecureTokenStore());
  await auth.load();

  runApp(
    ProviderScope(
      overrides: [authStateProvider.overrideWithValue(auth)],
      child: const LazyPodApp(),
    ),
  );
}
