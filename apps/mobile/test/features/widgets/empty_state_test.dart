import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lazypod_mobile/features/widgets/empty_state.dart';

void main() {
  testWidgets('minimal variant renders icon and title only', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: EmptyState(icon: Icons.inbox_outlined, title: 'Nothing here'),
        ),
      ),
    );

    expect(find.text('Nothing here'), findsOneWidget);
    expect(find.byIcon(Icons.inbox_outlined), findsOneWidget);
    // No explanation or CTA when the params are omitted.
    expect(find.byType(FilledButton), findsNothing);
  });

  testWidgets('full variant renders explanation and fires the CTA',
      (tester) async {
    var taps = 0;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: EmptyState(
            icon: Icons.article_outlined,
            title: 'No log output',
            explanation: 'The server returned no lines.',
            actionLabel: 'Retry',
            onAction: () => taps++,
          ),
        ),
      ),
    );

    expect(find.text('No log output'), findsOneWidget);
    expect(find.text('The server returned no lines.'), findsOneWidget);

    final cta = find.widgetWithText(FilledButton, 'Retry');
    expect(cta, findsOneWidget);
    // Primary CTA respects the 48x48dp minimum touch-target gate.
    final size = tester.getSize(cta);
    expect(size.height, greaterThanOrEqualTo(48));
    expect(size.width, greaterThanOrEqualTo(48));

    await tester.tap(cta);
    await tester.pump();
    expect(taps, 1);
  });
}
