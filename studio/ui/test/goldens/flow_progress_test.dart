import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/flows/flow_progress_strip.dart';
import 'package:ui/flows/flow_step_bar.dart';
import 'package:ui/flows/flow_step_pill.dart';

import '../frames/flow_progress.dart';
import '../frames/harness.dart';

/// The prototype of ADR 0076 (studio/docs/design/specs/flow-progress.md):
/// the bar of each flow on Flows, the progress strip of the flow editor
/// and the `step` blocks on its canvas, from fixed data, at the boards'
/// size (1440 × 1000) and at 1024 px wide. A running step's spinner is
/// shot 600 ms into its turn, so the frames are the same every time.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  setUpAll(() => S.load(const Locale('en')));

  const wide = Size(1440, 1000);
  const narrow = Size(1024, 800);

  Future<void> shoot(
    WidgetTester tester,
    String name,
    Widget page, {
    Size size = wide,
    Finder? hover,
  }) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(page));
    // SVG icons decode off the frame.
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    // A scrollbar fades in once its scroll view is measured.
    await tester.pump(const Duration(milliseconds: 300));
    if (hover != null) {
      final m = await tester.createGesture(kind: PointerDeviceKind.mouse);
      await m.addPointer(location: Offset.zero);
      addTearDown(m.removePointer);
      await m.moveTo(tester.getCenter(hover));
      // Past the tooltip's wait and its fade in; the spinner turns on by
      // whole turns (0.9 s), so it stands where it stood.
      await tester.pump(const Duration(milliseconds: 900));
      await tester.pump(const Duration(milliseconds: 900));
    }
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  FlowProgressVm running({
    bool collapsed = false,
    String? selected,
    String? open,
  }) => FlowProgressVm(
    run: rolloutRunning(),
    collapsed: collapsed,
    selected: selected,
    open: open,
  );

  Finder pill(String title) => find
      .ancestor(of: find.text(title), matching: find.byType(FlowStepPill))
      .first;

  group('Flows', () {
    testWidgets(
      'a bar per flow: running, failed, done, cancelled, never run, none',
      (t) => shoot(t, 'flow_progress_list', flowsWithProgress()),
    );
    testWidgets(
      'at 1024 px',
      (t) => shoot(
        t,
        'flow_progress_list_1024',
        flowsWithProgress(),
        size: narrow,
      ),
    );
    testWidgets(
      'a hover on the failed segment names its step',
      (t) => shoot(
        t,
        'flow_progress_list_hover',
        flowsWithProgress(),
        hover: find
            .descendant(
              of: find.byType(FlowStepBar).at(1),
              matching: find.byType(Tooltip),
            )
            .at(2),
      ),
    );
  });

  group('the flow editor', () {
    testWidgets(
      'a run in progress: the strip above the canvas',
      (t) => shoot(t, 'flow_progress_editor', rolloutEditor(running())),
    );
    testWidgets(
      'at 1024 px: the strip scrolls sideways',
      (t) => shoot(
        t,
        'flow_progress_editor_1024',
        rolloutEditor(running()),
        size: narrow,
      ),
    );
    testWidgets(
      'a pill selected: its step block selected on the canvas',
      (t) => shoot(
        t,
        'flow_progress_selected',
        rolloutEditor(
          running(selected: 'k3f9'),
          selected: 'backup_step',
        ),
      ),
    );
    testWidgets(
      'the repeat step open to its instances',
      (t) => shoot(
        t,
        'flow_progress_matrix',
        rolloutEditor(running(open: 'tanks/cfg')),
      ),
    );
    testWidgets(
      'the strip collapsed to one line',
      (t) => shoot(
        t,
        'flow_progress_collapsed',
        rolloutEditor(running(collapsed: true)),
      ),
    );
    testWidgets(
      'a hover on a pill shows its message',
      (t) => shoot(
        t,
        'flow_progress_hover',
        rolloutEditor(FlowProgressVm(run: rolloutAt(4))),
        hover: pill('Fetch firmware'),
      ),
    );
    testWidgets(
      '14 steps in 6 stages, long titles',
      (t) => shoot(
        t,
        'flow_progress_many',
        rolloutEditor(FlowProgressVm(run: manySteps())),
      ),
    );
    testWidgets(
      '14 steps at 1024 px',
      (t) => shoot(
        t,
        'flow_progress_many_1024',
        rolloutEditor(FlowProgressVm(run: manySteps())),
        size: narrow,
      ),
    );
  });

  group('a run in time', () {
    for (var moment = 1; moment <= 5; moment++) {
      testWidgets(
        'moment $moment',
        (t) => shoot(
          t,
          'flow_progress_run_$moment',
          rolloutEditor(FlowProgressVm(run: rolloutAt(moment))),
        ),
      );
    }
  });
}
