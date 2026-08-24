import 'package:flutter/widgets.dart';

import 'generated/app_localizations.dart';

/// Shorthand access to localized strings: `context.l10n.dashboardTitle`.
extension L10nX on BuildContext {
  AppLocalizations get l10n => AppLocalizations.of(this);
}
