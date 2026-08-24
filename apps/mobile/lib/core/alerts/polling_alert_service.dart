import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';

import '../api/api_client.dart';

/// Interim container-death alerts while the app process is alive.
///
/// Polls the snapshot endpoint on a fixed cadence and raises a local
/// notification for every container that disappeared from the running
/// set since the previous tick. This is the stopgap until the server
/// pushes state transitions (ADR-0004 follow-up); it deliberately does
/// NOT run in the background - Android suspends timers once the app is
/// backgrounded, and a full push relay (ntfy/FCM) is tracked separately.
class PollingAlertService with WidgetsBindingObserver {
  PollingAlertService({required ApiClient client, this.interval = const Duration(seconds: 30)})
      : _client = client;

  // ignore: unused_field
  final ApiClient _client;
  final Duration interval;

  final FlutterLocalNotificationsPlugin _plugin = FlutterLocalNotificationsPlugin();
  final Set<String> _lastRunning = <String>{};
  Timer? _timer;
  bool _initialized = false;
  bool _started = false;

  /// True while the periodic tick is active.
  bool get isStarted => _started;

  /// Begin observing; idempotent.
  Future<void> start() async {
    if (_started) return;
    if (!_initialized) {
      await _plugin.initialize(
        settings: const InitializationSettings(
          android: AndroidInitializationSettings('@mipmap/ic_launcher'),
        ),
      );
      _initialized = true;
    }
    WidgetsBinding.instance.addObserver(this);
    await _refreshBaseline();
    _timer = Timer.periodic(interval, (_) => _tick());
    _started = true;
  }

  /// Stop observing and release the observer registration; idempotent.
  void stop() {
    if (!_started && _timer == null) return;
    _timer?.cancel();
    _timer = null;
    _started = false;
    WidgetsBinding.instance.removeObserver(this);
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    // Re-baseline on resume so background gaps do not spam stale deaths.
    if (state == AppLifecycleState.resumed) {
      _refreshBaseline();
    }
  }

  Future<void> _refreshBaseline() async {
    try {
      final snapshot = await _client.snapshot();
      _lastRunning
        ..clear()
        ..addAll(snapshot.running.map((c) => c.id));
    } catch (_) {
      // Offline: keep the previous baseline; next successful tick decides.
    }
  }

  Future<void> _tick() async {
    final Set<String> current;
    try {
      final snapshot = await _client.snapshot();
      current = snapshot.running.map((c) => c.id).toSet();
    } catch (_) {
      return; // transient network failure: skip silently
    }

    final died = _lastRunning.difference(current);
    _lastRunning
      ..clear()
      ..addAll(current);

    for (final id in died) {
      await _plugin.show(
        id: id.hashCode,
        title: 'Container stopped',
        body: 'Container $id is no longer running.',
        notificationDetails: const NotificationDetails(
          android: AndroidNotificationDetails(
            'container-state',
            'Container state changes',
            importance: Importance.high,
            priority: Priority.high,
          ),
        ),
      );
    }
    if (died.isNotEmpty && kDebugMode) {
      debugPrint('PollingAlertService: notified for ${died.length} containers');
    }
  }
}
