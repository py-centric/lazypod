import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/pairing/pairing_payload.dart';

void main() {
  group('PairingPayload.parse', () {
    test('parses valid payload with percent-decoding', () {
      final payload = PairingPayload.parse(
        'lazypod://pair'
        '?u=http%3A%2F%2F192.168.1.50%3A8080&t=K7q2W9xQ%2BtE4r%3D',
      );
      expect(payload, isNotNull);
      expect(payload!.baseUrl, 'http://192.168.1.50:8080');
      expect(payload.apiToken, 'K7q2W9xQ+tE4r=');
    });

    test('rejects foreign schemes and hosts', () {
      expect(PairingPayload.parse('https://example.com?u=x&t=y'), isNull);
      expect(PairingPayload.parse('lazypod://other?u=x&t=y'), isNull);
    });

    test('rejects missing or empty required parameters', () {
      expect(PairingPayload.parse('lazypod://pair?t=only-token'), isNull);
      expect(PairingPayload.parse('lazypod://pair?u=http%3A%2F%2Fx'), isNull);
      expect(
        PairingPayload.parse('lazypod://pair?u=&t='),
        isNull,
        reason: 'empty values are invalid',
      );
    });

    test('ignores unknown parameters', () {
      final payload = PairingPayload.parse(
        'lazypod://pair?u=http%3A%2F%2Fx&t=tok&future=1',
      );
      expect(payload, isNotNull);
      expect(payload!.apiToken, 'tok');
    });

    test('returns null for garbage input', () {
      expect(PairingPayload.parse('not a uri at all ::::'), isNull);
      expect(PairingPayload.parse(''), isNull);
    });
  });
}
