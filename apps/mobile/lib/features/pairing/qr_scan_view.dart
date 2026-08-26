// Copyright (C) 2026 lazypod contributors
// SPDX-License-Identifier: AGPL-3.0-only

import 'package:flutter/material.dart';
import 'package:lazypod_mobile/core/pairing/pairing_payload.dart';
import 'package:lazypod_mobile/l10n/generated/app_localizations.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

/// Camera scanning view for pairing QR payloads.
///
/// Decoded content is validated against the payload grammar and returned
/// to the caller via [onPayload]; invalid codes surface an in-view error
/// (FR-006) while repeat detections are suppressed until the current one
/// resolves (FR-008). Camera errors (permission, hardware) degrade to a
/// localized explanation with manual entry still available (FR-007).
class QrScanView extends StatefulWidget {
  const QrScanView({
    super.key,
    required this.onPayload,
    this.scannerBuilder,
  });

  /// Called exactly once per accepted payload; pops back to the form.
  final ValueChanged<PairingPayload> onPayload;

  /// Test seam replacing the platform scanner widget. The builder receives
  /// the raw-detection callback to invoke with scanned string content.
  final Widget Function(BuildContext context, void Function(String raw))?
      scannerBuilder;

  @override
  State<QrScanView> createState() => _QrScanViewState();
}

class _QrScanViewState extends State<QrScanView> {
  bool _busy = false;
  String? _invalidMessage;
  bool _cameraError = false;

  void _handleRaw(String raw) {
    if (_busy || !mounted) return;
    _busy = true;
    final payload = PairingPayload.parse(raw);
    if (payload == null) {
      setState(() {
        _invalidMessage = AppLocalizations.of(context).invalidPairingCode;
        _busy = false;
      });
      return;
    }
    widget.onPayload(payload);
  }

  @override
  Widget build(BuildContext context) {
    final l10n = AppLocalizations.of(context);
    return Scaffold(
      appBar: AppBar(title: Text(l10n.scanQr)),
      body: Column(
        children: [
          if (_invalidMessage != null)
            Padding(
              padding: const EdgeInsets.all(12),
              child: Text(_invalidMessage!),
            ),
          Expanded(
            child: _cameraError
                ? Center(
                    child: Padding(
                      padding: const EdgeInsets.all(16),
                      child: Text(l10n.cameraNeeded),
                    ),
                  )
                : widget.scannerBuilder?.call(context, _handleRaw) ??
                    MobileScanner(
                      onDetect: (capture) {
                        for (final barcode in capture.barcodes) {
                          final raw = barcode.rawValue;
                          if (raw != null && raw.isNotEmpty) {
                            _handleRaw(raw);
                            return;
                          }
                        }
                      },
                      errorBuilder: (context, error) {
                        WidgetsBinding.instance.addPostFrameCallback((_) {
                          if (mounted) setState(() => _cameraError = true);
                        });
                        return const SizedBox.shrink();
                      },
                    ),
          ),
        ],
      ),
    );
  }
}
