// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

/// Decoder for the `lazypod://pair` QR payload grammar
/// (specs/001-qr-pairing/contracts/payload-grammar.md).
class PairingPayload {
  const PairingPayload({required this.baseUrl, required this.apiToken});

  /// Absolute server base address, percent-decoded.
  final String baseUrl;

  /// Current pairing credential, percent-decoded.
  final String apiToken;

  /// Parses raw scanned content.
  ///
  /// Returns null unless the payload uses the `lazypod://pair` scheme with
  /// non-empty `u` (base URL) and `t` (token) parameters. Unknown extra
  /// parameters are ignored so the grammar can evolve additively.
  static PairingPayload? parse(String raw) {
    final uri = Uri.tryParse(raw.trim());
    if (uri == null || uri.scheme != 'lazypod' || uri.host != 'pair') {
      return null;
    }
    final baseUrl = uri.queryParameters['u'];
    final apiToken = uri.queryParameters['t'];
    if (baseUrl == null || baseUrl.isEmpty) return null;
    if (apiToken == null || apiToken.isEmpty) return null;
    return PairingPayload(baseUrl: baseUrl, apiToken: apiToken);
  }
}
