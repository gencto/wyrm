import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/overlays/new_view_dialog.dart';
import 'package:ui/theme/common.dart';

import '../frames/harness.dart';

/// *New view* and *Details…* of a view project
/// (docs/design/specs/views-builder.md, "Who may open"): the company groups
/// that may open it, the groups Studio knows under the field, and the
/// notice of a view kept with roles before groups. At the canvas's
/// 1440 × 1000 and 2×.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  setUpAll(() => S.load(const Locale('en')));

  const known = ['OT-Engineers', 'Operators', 'Shift-Leads'];

  Future<void> shoot(WidgetTester tester, String name, Widget dialog) async {
    tester.view.physicalSize = const Size(2880, 2000);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    // Studio runs on the desktop: a caret, no touch handle.
    await tester.pumpWidget(
      frame(
        Center(child: dialog),
        theme: darkTheme().copyWith(platform: TargetPlatform.macOS),
      ),
    );
    await tester.pumpAndSettle();
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  testWidgets(
    'views: a new view picks groups from those Studio knows',
    (t) => shoot(
      t,
      'views_new_groups',
      NewViewDialog(idOf: (_) => 'pump-station', knownGroups: known),
    ),
  );

  testWidgets(
    'views: details of a view kept with roles',
    (t) => shoot(
      t,
      'views_details_legacy',
      NewViewDialog(
        idOf: (_) => 'pumps',
        knownGroups: known,
        editing: const NewViewVm(
          name: 'Pumps',
          tags: ['line2'],
          legacyRoles: ['operator', 'engineer'],
        ),
      ),
    ),
  );

  testWidgets(
    'views: details of a view open to two groups',
    (t) => shoot(
      t,
      'views_details_groups',
      NewViewDialog(
        idOf: (_) => 'pumps',
        knownGroups: known,
        editing: const NewViewVm(
          name: 'Pumps',
          tags: ['line2'],
          groups: ['OT-Engineers', 'Operators'],
          writes: true,
        ),
      ),
    ),
  );
}
