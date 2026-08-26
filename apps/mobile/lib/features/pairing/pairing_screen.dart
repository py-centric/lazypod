import 'package:flutter/material.dart';

import '../../core/api/api_client.dart';
import '../../core/auth/auth_state.dart';
import '../../core/models/models.dart';
import '../../core/pairing/pairing_payload.dart';
import '../../l10n/l10n.dart';
import 'qr_scan_view.dart';

/// Pairing form: server URL + bearer token.
///
/// Verification performs GET /version against the candidate server with the
/// supplied token; only on success are credentials written to secure storage
/// via [AuthState.pair].
class PairingScreen extends StatefulWidget {
  const PairingScreen({
    super.key,
    required this.auth,
    this.onSuccess,
    this.verifyOverride,
    this.scannerBuilder,
  });

  final AuthState auth;

  /// Invoked after successful pairing when provided (tests); otherwise the
  /// router redirect takes over automatically.
  final VoidCallback? onSuccess;

  /// Injectable verifier for tests; defaults to a one-off ApiClient call.
  final Future<ServerVersion> Function(Uri baseUri, String token)?
      verifyOverride;

  /// Test seam forwarded to [QrScanView]; see that class.
  final Widget Function(BuildContext, void Function(String raw))?
      scannerBuilder;

  @override
  State<PairingScreen> createState() => _PairingScreenState();
}

class _PairingScreenState extends State<PairingScreen> {
  final _formKey = GlobalKey<FormState>();
  late final TextEditingController _urlController;
  late final TextEditingController _tokenController;
  bool _obscureToken = true;
  bool _verifying = false;
  String? _invalidScanMessage;
  String? _errorMessage;

  @override
  void initState() {
    super.initState();
    _urlController = TextEditingController(text: widget.auth.serverUrl ?? '');
    _tokenController = TextEditingController();
  }

  @override
  void dispose() {
    _urlController.dispose();
    _tokenController.dispose();
    super.dispose();
  }

  String? _validateUrl(String? value) {
    if (AuthState.tryParseServerUrl(value ?? '') == null) {
      return context.l10n.pairingErrorInvalidUrl;
    }
    return null;
  }

  /// Opens the scanner (or its injected stand-in) and applies a decoded
  /// payload: fields fill, verification runs automatically (US1).
  Future<void> _scanQr() async {
    setState(() => _invalidScanMessage = null);
    final result = await Navigator.of(context).push<PairingPayload>(
      MaterialPageRoute<PairingPayload>(
        builder: (_) => QrScanView(
          onPayload: (payload) => Navigator.of(context).pop(payload),
          scannerBuilder: widget.scannerBuilder,
        ),
      ),
    );
    if (!mounted) return;
    if (result == null) return; // abandoned scan: typed values survive (US2)
    _urlController.text = result.baseUrl;
    _tokenController.text = result.apiToken;
    await _submit(scanned: true);
  }

  String? _validateToken(String? value) {
    if ((value ?? '').trim().isEmpty) {
      return context.l10n.pairingErrorRequiredToken;
    }
    return null;
  }

  /// Pairing must PROVE the credential: a public endpoint accepts any
  /// token, so verification performs an authenticated read
  /// (/api/v1/snapshot, limit-capped) and only then fetches /version for
  /// the confirmation card.
  Future<ServerVersion> _verify(Uri baseUri, String token) async {
    final override = widget.verifyOverride;
    if (override != null) return override(baseUri, token);
    final client = ApiClient(resolveBaseUri: () => baseUri, readToken: () async => token);
    await client.verifyCredentials(); // throws AuthFailure on bad tokens
    return client.version();
  }

  Future<void> _submit({bool scanned = false}) async {
    final l10n = context.l10n;
    if (!(_formKey.currentState?.validate() ?? false)) return;
    final uri = AuthState.tryParseServerUrl(_urlController.text)!;
    final token = _tokenController.text.trim();

    setState(() {
      _verifying = true;
      _errorMessage = null;
      _invalidScanMessage = null;
    });

    try {
      final version = await _verify(uri, token);
      await widget.auth.pair(uri.toString(), token);
      if (!mounted) return;
      // Cleartext caveat rides on the success toast so pairing stays a
      // single feedback cycle even over plain-http LAN addresses.
      final warning = uri.scheme == 'http' ? '\n${l10n.pairingCleartextWarning}' : '';
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            '${l10n.pairingSuccess(version.name, version.version)}$warning',
          ),
        ),
      );
      final onSuccess = widget.onSuccess;
      if (onSuccess != null) {
        onSuccess();
      }
      // Without an explicit callback the GoRouter refreshListenable reacts
      // to AuthState.pair() and redirects to /dashboard automatically.
    } catch (error) {
      if (!mounted) return;
      // Scanned stale codes get purpose-built copy (T020): the code decoded
      // fine but the server rejected it, typically after rotation.
      final message = scanned && error is AuthFailure
          ? l10n.stalePairingCode
          : l10n.pairingFailed(error.toString());
      setState(() => _errorMessage = message);
    } finally {
      if (mounted) setState(() => _verifying = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final l10n = context.l10n;
    final colorScheme = Theme.of(context).colorScheme;

    return Scaffold(
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 480),
            child: ListView(
              padding: const EdgeInsets.all(24),
              shrinkWrap: true,
              children: [
                Icon(Icons.dns_rounded, size: 56, color: colorScheme.primary),
                const SizedBox(height: 16),
                Text(
                  l10n.pairingTitle,
                  style: Theme.of(context).textTheme.headlineSmall,
                  textAlign: TextAlign.center,
                ),
                const SizedBox(height: 8),
                Text(
                  l10n.pairingSubtitle,
                  style: Theme.of(context).textTheme.bodyMedium,
                  textAlign: TextAlign.center,
                ),
                const SizedBox(height: 24),
                Form(
                  key: _formKey,
                  autovalidateMode: AutovalidateMode.onUserInteraction,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      TextFormField(
                        controller: _urlController,
                        keyboardType: TextInputType.url,
                        autofillHints: const [AutofillHints.url],
                        decoration: InputDecoration(
                          labelText: l10n.pairingUrlLabel,
                          hintText: l10n.pairingUrlHint,
                          prefixIcon: const Icon(Icons.link),
                        ),
                        validator: _validateUrl,
                      ),
                      const SizedBox(height: 16),
                      TextFormField(
                        controller: _tokenController,
                        obscureText: _obscureToken,
                        decoration: InputDecoration(
                          labelText: l10n.pairingTokenLabel,
                          hintText: l10n.pairingTokenHint,
                          prefixIcon: const Icon(Icons.key),
                          suffixIcon: IconButton(
                            tooltip:
                                _obscureToken ? l10n.pairingShowToken : l10n.pairingHideToken,
                            icon: Icon(
                                _obscureToken ? Icons.visibility : Icons.visibility_off),
                            onPressed: () =>
                                setState(() => _obscureToken = !_obscureToken),
                          ),
                        ),
                        validator: _validateToken,
                      ),
                      const SizedBox(height: 24),
                      OutlinedButton.icon(
                        onPressed: _verifying ? null : _scanQr,
                        icon: const Icon(Icons.qr_code_scanner),
                        label: Text(l10n.scanQr),
                        style: OutlinedButton.styleFrom(
                          minimumSize: const Size.fromHeight(48),
                        ),
                      ),
                      if (_invalidScanMessage != null) ...[
                        const SizedBox(height: 8),
                        Text(
                          _invalidScanMessage!,
                          style: TextStyle(
                            color: Theme.of(context).colorScheme.error,
                          ),
                        ),
                      ],
                      const SizedBox(height: 24),
                      FilledButton(
                        onPressed: _verifying ? null : _submit,
                        style: FilledButton.styleFrom(minimumSize: const Size.fromHeight(48)),
                        child: _verifying
                            ? Row(
                                mainAxisAlignment: MainAxisAlignment.center,
                                children: [
                                  const SizedBox(
                                    width: 18,
                                    height: 18,
                                    child: CircularProgressIndicator(strokeWidth: 2),
                                  ),
                                  const SizedBox(width: 12),
                                  Flexible(child: Text(l10n.pairingVerifying)),
                                ],
                              )
                            : Text(l10n.pairingVerifyButton),
                      ),
                    ],
                  ),
                ),
                if (_errorMessage != null) ...[
                  const SizedBox(height: 16),
                  Card(
                    margin: EdgeInsets.zero,
                    color: colorScheme.errorContainer,
                    child: Padding(
                      padding: const EdgeInsets.all(12),
                      child: Row(
                        children: [
                          Icon(Icons.error_outline, color: colorScheme.onErrorContainer),
                          const SizedBox(width: 8),
                          Expanded(
                            child: Text(
                              _errorMessage!,
                              style: TextStyle(color: colorScheme.onErrorContainer),
                            ),
                          ),
                        ],
                      ),
                    ),
                  ),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }
}
