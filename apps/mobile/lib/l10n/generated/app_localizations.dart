import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import 'package:intl/intl.dart' as intl;

import 'app_localizations_en.dart';

// ignore_for_file: type=lint

/// Callers can lookup localized strings with an instance of AppLocalizations
/// returned by `AppLocalizations.of(context)`.
///
/// Applications need to include `AppLocalizations.delegate()` in their app's
/// `localizationDelegates` list, and the locales they support in the app's
/// `supportedLocales` list. For example:
///
/// ```dart
/// import 'generated/app_localizations.dart';
///
/// return MaterialApp(
///   localizationsDelegates: AppLocalizations.localizationsDelegates,
///   supportedLocales: AppLocalizations.supportedLocales,
///   home: MyApplicationHome(),
/// );
/// ```
///
/// ## Update pubspec.yaml
///
/// Please make sure to update your pubspec.yaml to include the following
/// packages:
///
/// ```yaml
/// dependencies:
///   # Internationalization support.
///   flutter_localizations:
///     sdk: flutter
///   intl: any # Use the pinned version from flutter_localizations
///
///   # Rest of dependencies
/// ```
///
/// ## iOS Applications
///
/// iOS applications define key application metadata, including supported
/// locales, in an Info.plist file that is built into the application bundle.
/// To configure the locales supported by your app, you’ll need to edit this
/// file.
///
/// First, open your project’s ios/Runner.xcworkspace Xcode workspace file.
/// Then, in the Project Navigator, open the Info.plist file under the Runner
/// project’s Runner folder.
///
/// Next, select the Information Property List item, select Add Item from the
/// Editor menu, then select Localizations from the pop-up menu.
///
/// Select and expand the newly-created Localizations item then, for each
/// locale your application supports, add a new item and select the locale
/// you wish to add from the pop-up menu in the Value field. This list should
/// be consistent with the languages listed in the AppLocalizations.supportedLocales
/// property.
abstract class AppLocalizations {
  AppLocalizations(String locale)
    : localeName = intl.Intl.canonicalizedLocale(locale.toString());

  final String localeName;

  static AppLocalizations of(BuildContext context) {
    return Localizations.of<AppLocalizations>(context, AppLocalizations)!;
  }

  static const LocalizationsDelegate<AppLocalizations> delegate =
      _AppLocalizationsDelegate();

  /// A list of this localizations delegate along with the default localizations
  /// delegates.
  ///
  /// Returns a list of localizations delegates containing this delegate along with
  /// GlobalMaterialLocalizations.delegate, GlobalCupertinoLocalizations.delegate,
  /// and GlobalWidgetsLocalizations.delegate.
  ///
  /// Additional delegates can be added by appending to this list in
  /// MaterialApp. This list does not have to be used at all if a custom list
  /// of delegates is preferred or required.
  static const List<LocalizationsDelegate<dynamic>> localizationsDelegates =
      <LocalizationsDelegate<dynamic>>[
        delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalCupertinoLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ];

  /// A list of this localizations delegate's supported locales.
  static const List<Locale> supportedLocales = <Locale>[Locale('en')];

  /// No description provided for @appName.
  ///
  /// In en, this message translates to:
  /// **'LazyPod'**
  String get appName;

  /// No description provided for @retryLabel.
  ///
  /// In en, this message translates to:
  /// **'Retry'**
  String get retryLabel;

  /// No description provided for @refreshTooltip.
  ///
  /// In en, this message translates to:
  /// **'Refresh'**
  String get refreshTooltip;

  /// No description provided for @cancelLabel.
  ///
  /// In en, this message translates to:
  /// **'Cancel'**
  String get cancelLabel;

  /// No description provided for @confirmLabel.
  ///
  /// In en, this message translates to:
  /// **'Confirm'**
  String get confirmLabel;

  /// No description provided for @errorGeneric.
  ///
  /// In en, this message translates to:
  /// **'Something went wrong.'**
  String get errorGeneric;

  /// No description provided for @errorAuthExpired.
  ///
  /// In en, this message translates to:
  /// **'Session expired. Please pair with the server again.'**
  String get errorAuthExpired;

  /// No description provided for @errorNetwork.
  ///
  /// In en, this message translates to:
  /// **'Network error. Check the server address and your connectivity.'**
  String get errorNetwork;

  /// No description provided for @pairingTitle.
  ///
  /// In en, this message translates to:
  /// **'Connect to server'**
  String get pairingTitle;

  /// No description provided for @pairingSubtitle.
  ///
  /// In en, this message translates to:
  /// **'Enter your LazyPod server address and API token to begin monitoring.'**
  String get pairingSubtitle;

  /// No description provided for @pairingUrlLabel.
  ///
  /// In en, this message translates to:
  /// **'Server URL'**
  String get pairingUrlLabel;

  /// No description provided for @pairingUrlHint.
  ///
  /// In en, this message translates to:
  /// **'http://192.168.1.50:8080'**
  String get pairingUrlHint;

  /// No description provided for @pairingTokenLabel.
  ///
  /// In en, this message translates to:
  /// **'API token'**
  String get pairingTokenLabel;

  /// No description provided for @pairingTokenHint.
  ///
  /// In en, this message translates to:
  /// **'Bearer token issued by your LazyPod server'**
  String get pairingTokenHint;

  /// No description provided for @pairingVerifyButton.
  ///
  /// In en, this message translates to:
  /// **'Verify and connect'**
  String get pairingVerifyButton;

  /// No description provided for @pairingVerifying.
  ///
  /// In en, this message translates to:
  /// **'Verifying connection...'**
  String get pairingVerifying;

  /// No description provided for @pairingShowToken.
  ///
  /// In en, this message translates to:
  /// **'Show token'**
  String get pairingShowToken;

  /// No description provided for @pairingHideToken.
  ///
  /// In en, this message translates to:
  /// **'Hide token'**
  String get pairingHideToken;

  /// No description provided for @pairingErrorInvalidUrl.
  ///
  /// In en, this message translates to:
  /// **'Enter a valid http(s) URL, for example http://192.168.1.50:8080'**
  String get pairingErrorInvalidUrl;

  /// No description provided for @pairingErrorRequiredToken.
  ///
  /// In en, this message translates to:
  /// **'An API token is required'**
  String get pairingErrorRequiredToken;

  /// No description provided for @pairingSuccess.
  ///
  /// In en, this message translates to:
  /// **'Connected to {name} {version}'**
  String pairingSuccess(String name, String version);

  /// No description provided for @pairingFailed.
  ///
  /// In en, this message translates to:
  /// **'Verification failed: {reason}'**
  String pairingFailed(String reason);

  /// No description provided for @dashboardTitle.
  ///
  /// In en, this message translates to:
  /// **'Dashboard'**
  String get dashboardTitle;

  /// No description provided for @serverCardHeader.
  ///
  /// In en, this message translates to:
  /// **'Server'**
  String get serverCardHeader;

  /// No description provided for @versionLabel.
  ///
  /// In en, this message translates to:
  /// **'Version'**
  String get versionLabel;

  /// No description provided for @apiVersionLabel.
  ///
  /// In en, this message translates to:
  /// **'API version'**
  String get apiVersionLabel;

  /// No description provided for @capabilityActionsOn.
  ///
  /// In en, this message translates to:
  /// **'Actions capability: enabled'**
  String get capabilityActionsOn;

  /// No description provided for @capabilityActionsOff.
  ///
  /// In en, this message translates to:
  /// **'Actions capability: not advertised'**
  String get capabilityActionsOff;

  /// No description provided for @cardRunning.
  ///
  /// In en, this message translates to:
  /// **'Running'**
  String get cardRunning;

  /// No description provided for @cardStopped.
  ///
  /// In en, this message translates to:
  /// **'Stopped'**
  String get cardStopped;

  /// No description provided for @cardImages.
  ///
  /// In en, this message translates to:
  /// **'Images'**
  String get cardImages;

  /// No description provided for @cardVolumes.
  ///
  /// In en, this message translates to:
  /// **'Volumes'**
  String get cardVolumes;

  /// No description provided for @cardNetworks.
  ///
  /// In en, this message translates to:
  /// **'Networks'**
  String get cardNetworks;

  /// No description provided for @cardPods.
  ///
  /// In en, this message translates to:
  /// **'Pods'**
  String get cardPods;

  /// No description provided for @dashboardGeneratedAt.
  ///
  /// In en, this message translates to:
  /// **'Snapshot generated: {time}'**
  String dashboardGeneratedAt(String time);

  /// No description provided for @dashboardPartialErrorsTitle.
  ///
  /// In en, this message translates to:
  /// **'The server reported partial errors:'**
  String get dashboardPartialErrorsTitle;

  /// No description provided for @dashboardSnapshotUnavailable.
  ///
  /// In en, this message translates to:
  /// **'Snapshot is unavailable right now.'**
  String get dashboardSnapshotUnavailable;

  /// No description provided for @offlineBanner.
  ///
  /// In en, this message translates to:
  /// **'Offline: showing cached data'**
  String get offlineBanner;

  /// No description provided for @liveBadge.
  ///
  /// In en, this message translates to:
  /// **'Live'**
  String get liveBadge;

  /// No description provided for @reconnectBanner.
  ///
  /// In en, this message translates to:
  /// **'Connection interrupted: showing cached data'**
  String get reconnectBanner;

  /// No description provided for @staleDataChip.
  ///
  /// In en, this message translates to:
  /// **'Cached (updated {time})'**
  String staleDataChip(String time);

  /// No description provided for @containersTitle.
  ///
  /// In en, this message translates to:
  /// **'Containers'**
  String get containersTitle;

  /// No description provided for @filterAll.
  ///
  /// In en, this message translates to:
  /// **'All'**
  String get filterAll;

  /// No description provided for @filterRunning.
  ///
  /// In en, this message translates to:
  /// **'Running'**
  String get filterRunning;

  /// No description provided for @filterStopped.
  ///
  /// In en, this message translates to:
  /// **'Stopped'**
  String get filterStopped;

  /// No description provided for @containersEmpty.
  ///
  /// In en, this message translates to:
  /// **'No containers match this filter yet.'**
  String get containersEmpty;

  /// No description provided for @containersEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No containers found'**
  String get containersEmptyTitle;

  /// No description provided for @logsEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No log output'**
  String get logsEmptyTitle;

  /// No description provided for @inspectEmptyTitle.
  ///
  /// In en, this message translates to:
  /// **'No inspect data'**
  String get inspectEmptyTitle;

  /// No description provided for @statusDotSemantics.
  ///
  /// In en, this message translates to:
  /// **'Container state: {state}'**
  String statusDotSemantics(String state);

  /// No description provided for @detailOverviewTab.
  ///
  /// In en, this message translates to:
  /// **'Overview'**
  String get detailOverviewTab;

  /// No description provided for @detailInspectTab.
  ///
  /// In en, this message translates to:
  /// **'Inspect'**
  String get detailInspectTab;

  /// No description provided for @fieldId.
  ///
  /// In en, this message translates to:
  /// **'ID'**
  String get fieldId;

  /// No description provided for @fieldName.
  ///
  /// In en, this message translates to:
  /// **'Name'**
  String get fieldName;

  /// No description provided for @fieldImage.
  ///
  /// In en, this message translates to:
  /// **'Image'**
  String get fieldImage;

  /// No description provided for @fieldState.
  ///
  /// In en, this message translates to:
  /// **'State'**
  String get fieldState;

  /// No description provided for @fieldStatus.
  ///
  /// In en, this message translates to:
  /// **'Status'**
  String get fieldStatus;

  /// No description provided for @fieldEngine.
  ///
  /// In en, this message translates to:
  /// **'Engine'**
  String get fieldEngine;

  /// No description provided for @fieldCreated.
  ///
  /// In en, this message translates to:
  /// **'Created'**
  String get fieldCreated;

  /// No description provided for @fieldPorts.
  ///
  /// In en, this message translates to:
  /// **'Ports'**
  String get fieldPorts;

  /// No description provided for @valueNotReported.
  ///
  /// In en, this message translates to:
  /// **'-'**
  String get valueNotReported;

  /// No description provided for @inspectRefreshTooltip.
  ///
  /// In en, this message translates to:
  /// **'Refresh inspect output'**
  String get inspectRefreshTooltip;

  /// No description provided for @inspectEmpty.
  ///
  /// In en, this message translates to:
  /// **'No inspect output was returned by the server.'**
  String get inspectEmpty;

  /// No description provided for @actionsUnavailableNotice.
  ///
  /// In en, this message translates to:
  /// **'Start and stop actions are unavailable because this server does not advertise the actions capability.'**
  String get actionsUnavailableNotice;

  /// No description provided for @startAction.
  ///
  /// In en, this message translates to:
  /// **'Start'**
  String get startAction;

  /// No description provided for @stopAction.
  ///
  /// In en, this message translates to:
  /// **'Stop'**
  String get stopAction;

  /// No description provided for @dispatchStartTooltip.
  ///
  /// In en, this message translates to:
  /// **'Start this container'**
  String get dispatchStartTooltip;

  /// No description provided for @dispatchStopTooltip.
  ///
  /// In en, this message translates to:
  /// **'Stop this container'**
  String get dispatchStopTooltip;

  /// No description provided for @confirmStartTitle.
  ///
  /// In en, this message translates to:
  /// **'Start container?'**
  String get confirmStartTitle;

  /// No description provided for @confirmStartBody.
  ///
  /// In en, this message translates to:
  /// **'Container {name} will be started via the server.'**
  String confirmStartBody(String name);

  /// No description provided for @confirmStopTitle.
  ///
  /// In en, this message translates to:
  /// **'Stop container?'**
  String get confirmStopTitle;

  /// No description provided for @confirmStopBody.
  ///
  /// In en, this message translates to:
  /// **'Container {name} will be stopped gracefully via the server.'**
  String confirmStopBody(String name);

  /// No description provided for @actionQueued.
  ///
  /// In en, this message translates to:
  /// **'Dispatched {action} for {name}.'**
  String actionQueued(String action, String name);

  /// No description provided for @actionFailed.
  ///
  /// In en, this message translates to:
  /// **'Action failed: {reason}'**
  String actionFailed(String reason);

  /// No description provided for @logsTitle.
  ///
  /// In en, this message translates to:
  /// **'Logs'**
  String get logsTitle;

  /// No description provided for @logsFollowOnTooltip.
  ///
  /// In en, this message translates to:
  /// **'Following latest output (tap to pause)'**
  String get logsFollowOnTooltip;

  /// No description provided for @logsFollowOffTooltip.
  ///
  /// In en, this message translates to:
  /// **'Follow latest output'**
  String get logsFollowOffTooltip;

  /// No description provided for @logsFollowResumeChip.
  ///
  /// In en, this message translates to:
  /// **'Resume live tail'**
  String get logsFollowResumeChip;

  /// No description provided for @logsTailCount.
  ///
  /// In en, this message translates to:
  /// **'Last {count} lines'**
  String logsTailCount(int count);

  /// No description provided for @logsEmpty.
  ///
  /// In en, this message translates to:
  /// **'No log lines were returned by the server.'**
  String get logsEmpty;

  /// No description provided for @settingsTitle.
  ///
  /// In en, this message translates to:
  /// **'Servers'**
  String get settingsTitle;

  /// No description provided for @activeServerHeader.
  ///
  /// In en, this message translates to:
  /// **'Active server'**
  String get activeServerHeader;

  /// No description provided for @serverNotConfigured.
  ///
  /// In en, this message translates to:
  /// **'No server is configured on this device yet.'**
  String get serverNotConfigured;

  /// No description provided for @connectionDetailsHeader.
  ///
  /// In en, this message translates to:
  /// **'Connection details'**
  String get connectionDetailsHeader;

  /// No description provided for @capabilitiesHeader.
  ///
  /// In en, this message translates to:
  /// **'Capabilities'**
  String get capabilitiesHeader;

  /// No description provided for @logoutButton.
  ///
  /// In en, this message translates to:
  /// **'Sign out'**
  String get logoutButton;

  /// No description provided for @logoutConfirmTitle.
  ///
  /// In en, this message translates to:
  /// **'Sign out?'**
  String get logoutConfirmTitle;

  /// No description provided for @logoutConfirmBody.
  ///
  /// In en, this message translates to:
  /// **'Your local API token will be removed from secure storage on this device.'**
  String get logoutConfirmBody;

  /// No description provided for @logoutDone.
  ///
  /// In en, this message translates to:
  /// **'Signed out. Pair again to reconnect.'**
  String get logoutDone;

  /// No description provided for @actionEngineMissing.
  ///
  /// In en, this message translates to:
  /// **'Engine information unavailable; pull to refresh and retry.'**
  String get actionEngineMissing;

  /// No description provided for @navDashboard.
  ///
  /// In en, this message translates to:
  /// **'Dashboard'**
  String get navDashboard;

  /// No description provided for @navContainers.
  ///
  /// In en, this message translates to:
  /// **'Containers'**
  String get navContainers;

  /// No description provided for @navServers.
  ///
  /// In en, this message translates to:
  /// **'Servers'**
  String get navServers;

  /// No description provided for @pairingCleartextWarning.
  ///
  /// In en, this message translates to:
  /// **'Plain HTTP: the token travels unencrypted on this network. Prefer HTTPS or a VPN.'**
  String get pairingCleartextWarning;

  /// No description provided for @builtByPyCentric.
  ///
  /// In en, this message translates to:
  /// **'Built by PyCentric'**
  String get builtByPyCentric;

  /// No description provided for @copyrightPyCentric.
  ///
  /// In en, this message translates to:
  /// **'Copyright PyCentric'**
  String get copyrightPyCentric;

  /// No description provided for @aboutViewTooltip.
  ///
  /// In en, this message translates to:
  /// **'View app information'**
  String get aboutViewTooltip;

  /// No description provided for @scanQr.
  ///
  /// In en, this message translates to:
  /// **'Scan QR'**
  String get scanQr;

  /// No description provided for @invalidPairingCode.
  ///
  /// In en, this message translates to:
  /// **'Unrecognised pairing code. Use manual entry or rescan.'**
  String get invalidPairingCode;

  /// No description provided for @cameraNeeded.
  ///
  /// In en, this message translates to:
  /// **'Camera access is required to scan. Enable it in system settings, or use manual entry.'**
  String get cameraNeeded;

  /// No description provided for @stalePairingCode.
  ///
  /// In en, this message translates to:
  /// **'This code was rejected by the server. Ask the operator for a fresh one.'**
  String get stalePairingCode;
}

class _AppLocalizationsDelegate
    extends LocalizationsDelegate<AppLocalizations> {
  const _AppLocalizationsDelegate();

  @override
  Future<AppLocalizations> load(Locale locale) {
    return SynchronousFuture<AppLocalizations>(lookupAppLocalizations(locale));
  }

  @override
  bool isSupported(Locale locale) =>
      <String>['en'].contains(locale.languageCode);

  @override
  bool shouldReload(_AppLocalizationsDelegate old) => false;
}

AppLocalizations lookupAppLocalizations(Locale locale) {
  // Lookup logic when only language code is specified.
  switch (locale.languageCode) {
    case 'en':
      return AppLocalizationsEn();
  }

  throw FlutterError(
    'AppLocalizations.delegate failed to load unsupported locale "$locale". This is likely '
    'an issue with the localizations generation tool. Please file an issue '
    'on GitHub with a reproducible sample app and the gen-l10n configuration '
    'that was used.',
  );
}
