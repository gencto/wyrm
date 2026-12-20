import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../frames/explorer.dart' show shellWith;
import '../frames/harness.dart';
import '../frames/sites.dart';

/// Board *Studio · Sites* with the outputs of ADR 0056: the brokers above
/// and the outputs in the top row (a platform link, ADR 0074, and a
/// history sync link, each with its category, state, last send and what
/// waits), the history sync link picked in the inspector.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }
  setUpAll(() => S.load(const Locale('en')));

  testWidgets('sites with outputs', (tester) async {
    tester.view.physicalSize = const Size(1364, 940);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(sitesOutputs()));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('sites_outputs.png'),
    );
  });

  testWidgets('sites while plant does not answer', (tester) async {
    tester.view.physicalSize = const Size(1440, 1000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      frame(
        shellWith(
          sitesStale(),
          selected: 5,
          offline:
              'plant does not answer. Shown: the last it answered, 8 min ago.',
        ),
      ),
    );
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('offline_sites.png'),
    );
  });
}
