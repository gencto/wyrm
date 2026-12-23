import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/theme/common.dart';

import '../frames/drafts.dart';
import '../frames/harness.dart';

/// The inbox of drafts (ADR 0058, amendment 2) in both themes, at the
/// canvas's 1440 × 1000 and 2×.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  setUpAll(() => S.load(const Locale('en')));

  for (final (name, make) in [
    ('drafts_page', draftOfPage),
    ('drafts_flow', draftOfFlowStale),
    ('drafts_flow_placed', draftOfFlowPlaced),
    ('drafts_fields', draftOfFields),
    ('drafts_html', draftOfHtml),
    ('drafts_empty', draftsEmpty),
  ]) {
    for (final (suffix, theme) in [
      ('', darkTheme()),
      ('_light', lightTheme()),
    ]) {
      testWidgets('drafts: $name$suffix', (tester) async {
        tester.view
          ..physicalSize = const Size(2880, 2000)
          ..devicePixelRatio = 2;
        addTearDown(tester.view.reset);
        await tester.pumpWidget(
          frame(
            make(),
            theme: theme.copyWith(platform: TargetPlatform.macOS),
          ),
        );
        await tester.pumpAndSettle();
        await expectLater(
          find.byType(MaterialApp),
          matchesGoldenFile('$name$suffix.png'),
        );
      });
    }
  }
}
