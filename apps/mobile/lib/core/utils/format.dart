import 'dart:convert';

/// Display formatting helpers shared across feature screens.

/// Pretty-prints an inspect payload. The server pre-redacts secrets and
/// usually returns formatted JSON already; this normalizes spacing when the
/// payload happens to be compact, falling back to the raw string otherwise.
String prettyJson(String raw) {
  if (raw.trim().isEmpty) return raw;
  try {
    final decoded = const JsonDecoder().convert(raw);
    const encoder = JsonEncoder.withIndent('  ');
    return encoder.convert(decoded);
  } on FormatException {
    return raw;
  }
}

/// Renders arbitrary ports payloads (list/map/string/null) as text.
String renderPorts(Object? ports) {
  if (ports == null) return '';
  if (ports is String) return ports;
  try {
    return const JsonEncoder.withIndent('  ').convert(ports);
  } on JsonUnsupportedObjectError {
    return ports.toString();
  }
}

String formatDateTime(DateTime? value) {
  if (value == null) return '';
  final local = value.toLocal();
  String two(int n) => n.toString().padLeft(2, '0');
  return '${local.year}-${two(local.month)}-${two(local.day)} '
      '${two(local.hour)}:${two(local.minute)}:${two(local.second)}';
}
