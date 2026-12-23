import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/theme/common.dart';

import '../frames/harness.dart';

/// What Studio asks when an HTML page of a view wants to set a value
/// (ADR 0058): as it comes up, with *Write* taking no press yet, and once
/// it does.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  setUpAll(() => S.load(const Locale('en')));

  Future<void> shoot(
    WidgetTester tester,
    String name, {
    required ThemeData theme,
    String payload = '42',
    bool armed = false,
  }) async {
    tester.view.physicalSize = const Size(1800, 1400);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      frame(
        ConfirmDialog(
          title: S.current.viewsConfirmSetTitle,
          message: S.current.artifactAskSet(
            'pumps.html',
            'wy/plant/downstream/modbus/pumps/p1/setpoint',
            payload,
          ),
          confirm: S.current.viewsWrite,
          cancel: S.current.viewsCancel,
          unasked: true,
        ),
        theme: theme.copyWith(platform: TargetPlatform.macOS),
      ),
    );
    await tester.pump();
    if (armed) {
      await tester.pump(ConfirmDialog.settle);
    }
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  testWidgets(
    'as it comes up: Write takes no press',
    (t) => shoot(t, 'artifact_ask', theme: darkTheme()),
  );

  testWidgets(
    'as it comes up, light',
    (t) => shoot(t, 'artifact_ask_light', theme: lightTheme()),
  );

  testWidgets(
    'after a moment: Write takes one',
    (t) => shoot(t, 'artifact_ask_armed', theme: darkTheme(), armed: true),
  );

  testWidgets(
    'a long value scrolls in its box, the buttons stay',
    (t) => shoot(
      t,
      'artifact_ask_long',
      theme: lightTheme(),
      payload: '"${'recipe step, ' * 70}"',
      armed: true,
    ),
  );
}
