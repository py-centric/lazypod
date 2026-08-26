// ignore: unused_import
import 'package:intl/intl.dart' as intl;

import 'app_localizations.dart';

// ignore_for_file: type=lint

/// The translations for English (`en`).
class AppLocalizationsEn extends AppLocalizations {
  AppLocalizationsEn([String locale = 'en']) : super(locale);

  @override
  String get appName => 'LazyPod';

  @override
  String get retryLabel => 'Retry';

  @override
  String get refreshTooltip => 'Refresh';

  @override
  String get cancelLabel => 'Cancel';

  @override
  String get confirmLabel => 'Confirm';

  @override
  String get errorGeneric => 'Something went wrong.';

  @override
  String get errorAuthExpired =>
      'Session expired. Please pair with the server again.';

  @override
  String get errorNetwork =>
      'Network error. Check the server address and your connectivity.';

  @override
  String get pairingTitle => 'Connect to server';

  @override
  String get pairingSubtitle =>
      'Enter your LazyPod server address and API token to begin monitoring.';

  @override
  String get pairingUrlLabel => 'Server URL';

  @override
  String get pairingUrlHint => 'http://192.168.1.50:8080';

  @override
  String get pairingTokenLabel => 'API token';

  @override
  String get pairingTokenHint => 'Bearer token issued by your LazyPod server';

  @override
  String get pairingVerifyButton => 'Verify and connect';

  @override
  String get pairingVerifying => 'Verifying connection...';

  @override
  String get pairingShowToken => 'Show token';

  @override
  String get pairingHideToken => 'Hide token';

  @override
  String get pairingErrorInvalidUrl =>
      'Enter a valid http(s) URL, for example http://192.168.1.50:8080';

  @override
  String get pairingErrorRequiredToken => 'An API token is required';

  @override
  String pairingSuccess(String name, String version) {
    return 'Connected to $name $version';
  }

  @override
  String pairingFailed(String reason) {
    return 'Verification failed: $reason';
  }

  @override
  String get dashboardTitle => 'Dashboard';

  @override
  String get serverCardHeader => 'Server';

  @override
  String get versionLabel => 'Version';

  @override
  String get apiVersionLabel => 'API version';

  @override
  String get capabilityActionsOn => 'Actions capability: enabled';

  @override
  String get capabilityActionsOff => 'Actions capability: not advertised';

  @override
  String get cardRunning => 'Running';

  @override
  String get cardStopped => 'Stopped';

  @override
  String get cardImages => 'Images';

  @override
  String get cardVolumes => 'Volumes';

  @override
  String get cardNetworks => 'Networks';

  @override
  String get cardPods => 'Pods';

  @override
  String dashboardGeneratedAt(String time) {
    return 'Snapshot generated: $time';
  }

  @override
  String get dashboardPartialErrorsTitle =>
      'The server reported partial errors:';

  @override
  String get dashboardSnapshotUnavailable =>
      'Snapshot is unavailable right now.';

  @override
  String get offlineBanner => 'Offline: showing cached data';

  @override
  String get liveBadge => 'Live';

  @override
  String get reconnectBanner => 'Connection interrupted: showing cached data';

  @override
  String staleDataChip(String time) {
    return 'Cached (updated $time)';
  }

  @override
  String get containersTitle => 'Containers';

  @override
  String get filterAll => 'All';

  @override
  String get filterRunning => 'Running';

  @override
  String get filterStopped => 'Stopped';

  @override
  String get containersEmpty => 'No containers match this filter yet.';

  @override
  String get containersEmptyTitle => 'No containers found';

  @override
  String get logsEmptyTitle => 'No log output';

  @override
  String get inspectEmptyTitle => 'No inspect data';

  @override
  String statusDotSemantics(String state) {
    return 'Container state: $state';
  }

  @override
  String get detailOverviewTab => 'Overview';

  @override
  String get detailInspectTab => 'Inspect';

  @override
  String get fieldId => 'ID';

  @override
  String get fieldName => 'Name';

  @override
  String get fieldImage => 'Image';

  @override
  String get fieldState => 'State';

  @override
  String get fieldStatus => 'Status';

  @override
  String get fieldEngine => 'Engine';

  @override
  String get fieldCreated => 'Created';

  @override
  String get fieldPorts => 'Ports';

  @override
  String get valueNotReported => '-';

  @override
  String get inspectRefreshTooltip => 'Refresh inspect output';

  @override
  String get inspectEmpty => 'No inspect output was returned by the server.';

  @override
  String get actionsUnavailableNotice =>
      'Start and stop actions are unavailable because this server does not advertise the actions capability.';

  @override
  String get startAction => 'Start';

  @override
  String get stopAction => 'Stop';

  @override
  String get dispatchStartTooltip => 'Start this container';

  @override
  String get dispatchStopTooltip => 'Stop this container';

  @override
  String get confirmStartTitle => 'Start container?';

  @override
  String confirmStartBody(String name) {
    return 'Container $name will be started via the server.';
  }

  @override
  String get confirmStopTitle => 'Stop container?';

  @override
  String confirmStopBody(String name) {
    return 'Container $name will be stopped gracefully via the server.';
  }

  @override
  String actionQueued(String action, String name) {
    return 'Dispatched $action for $name.';
  }

  @override
  String actionFailed(String reason) {
    return 'Action failed: $reason';
  }

  @override
  String get logsTitle => 'Logs';

  @override
  String get logsFollowOnTooltip => 'Following latest output (tap to pause)';

  @override
  String get logsFollowOffTooltip => 'Follow latest output';

  @override
  String get logsFollowResumeChip => 'Resume live tail';

  @override
  String logsTailCount(int count) {
    return 'Last $count lines';
  }

  @override
  String get logsEmpty => 'No log lines were returned by the server.';

  @override
  String get settingsTitle => 'Servers';

  @override
  String get activeServerHeader => 'Active server';

  @override
  String get serverNotConfigured =>
      'No server is configured on this device yet.';

  @override
  String get connectionDetailsHeader => 'Connection details';

  @override
  String get capabilitiesHeader => 'Capabilities';

  @override
  String get logoutButton => 'Sign out';

  @override
  String get logoutConfirmTitle => 'Sign out?';

  @override
  String get logoutConfirmBody =>
      'Your local API token will be removed from secure storage on this device.';

  @override
  String get logoutDone => 'Signed out. Pair again to reconnect.';

  @override
  String get actionEngineMissing =>
      'Engine information unavailable; pull to refresh and retry.';

  @override
  String get navDashboard => 'Dashboard';

  @override
  String get navContainers => 'Containers';

  @override
  String get navServers => 'Servers';

  @override
  String get pairingCleartextWarning =>
      'Plain HTTP: the token travels unencrypted on this network. Prefer HTTPS or a VPN.';

  @override
  String get builtByPyCentric => 'Built by PyCentric';

  @override
  String get copyrightPyCentric => 'Copyright PyCentric';

  @override
  String get aboutViewTooltip => 'View app information';

  @override
  String get scanQr => 'Scan QR';

  @override
  String get invalidPairingCode =>
      'Unrecognised pairing code. Use manual entry or rescan.';

  @override
  String get cameraNeeded =>
      'Camera access is required to scan. Enable it in system settings, or use manual entry.';

  @override
  String get stalePairingCode =>
      'This code was rejected by the server. Ask the operator for a fresh one.';
}
