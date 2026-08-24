import 'package:flutter/foundation.dart';

import '../api/api_client.dart';
import 'token_store.dart';

/// Observable pairing state shared between the router (refreshListenable),
/// the pairing screen and the settings screen.
///
/// Deliberately a plain [ChangeNotifier] outside Riverpod: it must exist and
/// be loaded before the first router redirect runs, which happens in main().
class AuthState extends ChangeNotifier {
  AuthState(this._store);

  final TokenStore _store;

  String? _serverUrl;
  String? _token;

  String? get serverUrl => _serverUrl;
  String? get token => _token;

  bool get isPaired =>
      _serverUrl != null && _serverUrl!.isNotEmpty && _token != null && _token!.isNotEmpty;

  /// Reads persisted credentials once during bootstrap.
  Future<void> load() async {
    _serverUrl = await _store.readServerUrl();
    _token = await _store.readToken();
    notifyListeners();
  }

  /// Persists verified credentials. Call only after GET /version succeeded.
  Future<void> pair(String serverUrl, String bearerToken) async {
    final normalizedUrl = _normalizeUrl(serverUrl);
    await _store.writeServerUrl(normalizedUrl);
    await _store.writeToken(bearerToken);
    _serverUrl = normalizedUrl;
    _token = bearerToken;
    notifyListeners();
  }

  /// Logout: revokes the local token (secure storage) and forgets the URL.
  Future<void> logout() async {
    await _store.clear();
    _serverUrl = null;
    _token = null;
    notifyListeners();
  }

  Uri get baseUri => Uri.parse(_normalizeUrl(_serverUrl ?? 'http://127.0.0.1:8080'));

  /// Builds an [ApiClient] bound to this state; base URI and token are
  /// resolved per request so re-pairing needs no client rebuild.
  ApiClient buildClient() => ApiClient(
        resolveBaseUri: () => baseUri,
        readToken: () async => _token,
      );

  static String _normalizeUrl(String value) {
    var trimmed = value.trim();
    if (!trimmed.contains('://')) {
      trimmed = 'http://$trimmed';
    }
    while (trimmed.endsWith('/')) {
      trimmed = trimmed.substring(0, trimmed.length - 1);
    }
    return trimmed;
  }

  /// Validates a candidate URL for the pairing form.
  static Uri? tryParseServerUrl(String input) {
    final normalized = _normalizeUrl(input);
    final uri = Uri.tryParse(normalized);
    if (uri == null || !uri.isScheme('http') && !uri.isScheme('https')) {
      return null;
    }
    if (uri.host.isEmpty) return null;
    return uri;
  }
}
