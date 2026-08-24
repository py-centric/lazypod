import 'package:flutter_secure_storage/flutter_secure_storage.dart';

/// Persistence boundary for pairing credentials.
///
/// Tokens are stored exclusively via [SecureTokenStore] (Android Keystore
/// backed). Shared preferences must never hold bearer tokens.
abstract interface class TokenStore {
  static const serverUrlKey = 'lazypod.server_url';
  static const tokenKey = 'lazypod.bearer_token';

  Future<String?> readServerUrl();
  Future<void> writeServerUrl(String value);
  Future<String?> readToken();
  Future<void> writeToken(String value);

  /// Removes all locally stored credentials ("logout revokes local token").
  Future<void> clear();
}

/// Production implementation backed by flutter_secure_storage.
class SecureTokenStore implements TokenStore {
  SecureTokenStore({FlutterSecureStorage? storage})
      : _storage = storage ?? const FlutterSecureStorage();

  final FlutterSecureStorage _storage;

  @override
  Future<String?> readServerUrl() => _storage.read(key: TokenStore.serverUrlKey);

  @override
  Future<void> writeServerUrl(String value) =>
      _storage.write(key: TokenStore.serverUrlKey, value: value);

  @override
  Future<String?> readToken() => _storage.read(key: TokenStore.tokenKey);

  @override
  Future<void> writeToken(String value) =>
      _storage.write(key: TokenStore.tokenKey, value: value);

  @override
  Future<void> clear() async {
    await _storage.delete(key: TokenStore.serverUrlKey);
    await _storage.delete(key: TokenStore.tokenKey);
  }
}

/// In-memory implementation for widget and unit tests only.
class MemoryTokenStore implements TokenStore {
  final Map<String, String> values = {};

  @override
  Future<String?> readServerUrl() async => values[TokenStore.serverUrlKey];

  @override
  Future<void> writeServerUrl(String value) async =>
      values[TokenStore.serverUrlKey] = value;

  @override
  Future<String?> readToken() async => values[TokenStore.tokenKey];

  @override
  Future<void> writeToken(String value) async =>
      values[TokenStore.tokenKey] = value;

  @override
  Future<void> clear() async => values.clear();
}
