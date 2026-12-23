import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/theme/common.dart';

import '../frames/assistant.dart';
import '../frames/harness.dart';

/// Boards *Assistant*, *AssistantRun*, *AssistantDone*, *AssistantFailed*:
/// a task that waits for approval, the same task after a refused approval,
/// a step with the model's words and a fix, a step that deploys a flow, its
/// run, how it ended (with the
/// review and the ways out, or while the model reviews), *Same for more
/// units?*, and a replaced plan.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }
  setUpAll(() => S.load(const Locale('en')));

  testWidgets('assistant plan', (tester) async {
    tester.view.physicalSize = const Size(1364, 1400);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(assistantPlan()));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('assistant_plan.png'),
    );
  });

  testWidgets('assistant approval refused', (tester) async {
    tester.view.physicalSize = const Size(1364, 1400);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      frame(
        assistantPlan(
          refusal:
              'step 2 may be sent 290 s after this approval (the waits '
              'before it), and its approval is good for 300 s: leave it out '
              'and ask for it as a follow-up when this plan is done',
        ),
      ),
    );
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('assistant_refused.png'),
    );
  });

  testWidgets('assistant run', (tester) async {
    tester.view.physicalSize = const Size(1364, 940);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(assistantRun()));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('assistant_run.png'),
    );
  });

  testWidgets('assistant done', (tester) async {
    tester.view.physicalSize = const Size(1364, 940);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(assistantDone()));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('assistant_done.png'),
    );
  });

  testWidgets('assistant failed', (tester) async {
    tester.view.physicalSize = const Size(1364, 1260);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(assistantFailed()));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('assistant_failed.png'),
    );
  });

  for (final (name, height, board, theme) in [
    ('assistant_drafts', 1150.0, assistantDrafts, darkTheme()),
    ('assistant_drafts_light', 1150.0, assistantDrafts, lightTheme()),
    ('assistant_rights_light', 1400.0, assistantRights, lightTheme()),
    ('assistant_fix', 1400.0, assistantFix, darkTheme()),
    ('assistant_deploy', 1000.0, assistantDeploy, darkTheme()),
    ('assistant_more', 1100.0, assistantMore, darkTheme()),
    ('assistant_replaced', 940.0, assistantReplaced, darkTheme()),
    (
      'assistant_reviewing',
      940.0,
      () => assistantFailed(reviewing: true),
      darkTheme(),
    ),
    ('assistant_rights', 1400.0, assistantRights, darkTheme()),
    ('assistant_drawer', 940.0, assistantDrawer, darkTheme()),
    ('assistant_drawer_found', 1000.0, assistantDrawerFound, darkTheme()),
    ('assistant_key_picker', 700.0, assistantKeyPicker, darkTheme()),
  ]) {
    testWidgets(name, (tester) async {
      tester.view.physicalSize = Size(1364, height);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(frame(board(), theme: theme));
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 50)),
      );
      // the spinner turns for ever: frames are pumped, never settled
      await tester.pump(const Duration(milliseconds: 300));
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('$name.png'),
      );
    });
  }

  testWidgets('assistant ask', (tester) async {
    tester.view.physicalSize = const Size(1364, 940);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(assistantAsk()));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    await expectLater(
      find.byType(MaterialApp),
      matchesGoldenFile('assistant_ask.png'),
    );
  });
}
