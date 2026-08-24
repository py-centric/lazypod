import 'dart:math';

import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/core/ws/stream_socket.dart';

/// Test double pinning the jitter draw to a fixed value in [0, 1].
class _ForcedRandom implements Random {
  _ForcedRandom(this.draw);

  final double Function() draw;

  @override
  double nextDouble() => draw();

  @override
  bool nextBool() => throw UnimplementedError();

  @override
  int nextInt(int max) => (draw() * max).floor().clamp(0, max - 1);
}

Duration _capFor(int attempt) {
  final exponentialMs =
      kReconnectBaseDelay.inMilliseconds * pow(2, attempt).toDouble();
  return Duration(
      milliseconds:
          min(exponentialMs, kReconnectMaxDelay.inMilliseconds.toDouble()).round());
}

void main() {
  group('backoffDelay', () {
    test('full jitter stays within [0, base * 2^attempt]', () {
      final rng = Random(42);
      for (var attempt = 0; attempt < 24; attempt++) {
        final cap = _capFor(attempt);
        final delay = backoffDelay(attempt, random: rng);
        expect(
          delay.inMilliseconds,
          inInclusiveRange(0, cap.inMilliseconds),
          reason: 'attempt $attempt produced $delay, cap was $cap',
        );
      }
    });

    test('zero jitter collapses to no delay', () {
      final delay = backoffDelay(5, random: _ForcedRandom(() => 0.0));
      expect(delay, Duration.zero);
    });

    test('full jitter draws exactly the per-attempt cap', () {
      double alwaysOne() => 1.0;
      expect(backoffDelay(0, random: _ForcedRandom(alwaysOne)),
          const Duration(milliseconds: 500));
      expect(backoffDelay(1, random: _ForcedRandom(alwaysOne)),
          const Duration(seconds: 1));
      expect(backoffDelay(2, random: _ForcedRandom(alwaysOne)),
          const Duration(seconds: 2));
      // 500 ms * 2^6 = 32 s, clamped to the 30 s ceiling.
      expect(backoffDelay(6, random: _ForcedRandom(alwaysOne)),
          kReconnectMaxDelay);
    });

    test('caps at 30 seconds regardless of attempt count', () {
      double alwaysOne() => 1.0;
      for (final attempt in const [7, 10, 20, 100]) {
        expect(backoffDelay(attempt, random: _ForcedRandom(alwaysOne)),
            kReconnectMaxDelay,
            reason: 'attempt $attempt must cap at $kReconnectMaxDelay');
      }
    });

    test('is deterministic for a seeded Random', () {
      final a = backoffDelay(3, random: Random(7));
      final b = backoffDelay(3, random: Random(7));
      expect(a, b);
    });

    test('watchdog window constant is 15 seconds', () {
      expect(kWatchdogInterval, const Duration(seconds: 15));
    });
  });
}
