import 'dart:io';

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/flows/flow_pipeline_button.dart';
import 'package:ui/flows/flow_pipeline_view.dart';
import 'package:ui/flows/flow_progress.dart';
import 'package:ui/flows/flow_step_bar.dart';
import 'package:ui/flows/flow_step_pill.dart';

import '../frames/flow_progress.dart';
import '../frames/harness.dart';

/// The prototype of ADR 0076 (studio/docs/design/specs/flow-progress.md):
/// the bar of each flow on Flows, the pipeline button and popup of the
/// flow editor and the `step` blocks on its canvas, from fixed data, at
/// the boards' size (1440 × 1000) and at 1024 px wide. A running step's
/// spinner is shot 600 ms into its turn, so the frames are the same every
/// time.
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

  FlowPipelineVm running({
    bool named = false,
    String? selected,
    String? open,
  }) => FlowPipelineVm(
    run: rolloutRunning(named: named),
    selected: selected,
    open: open,
  );

  FlowPipelineVm at(int moment) => FlowPipelineVm(run: rolloutAt(moment));

  Finder pill(String title) => find
      .ancestor(of: find.text(title), matching: find.byType(FlowStepPill))
      .first;

  group('Flows', () {
    testWidgets(
      'a bar per flow: running, failed, done (one step skipped), never run, '
      'none (an empty cell)',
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
    for (var moment = 1; moment <= 3; moment++) {
      testWidgets(
        'the column follows the steps: moment $moment',
        (t) => shoot(t, 'flow_progress_list_steps_$moment', flowsSteps(moment)),
      );
    }
  });

  group('offline', () {
    testWidgets(
      'the site away: a stale run, and a run not known',
      (t) => shoot(t, 'flow_progress_list_offline', flowsOffline()),
    );
    testWidgets(
      'the popup of a stale run',
      (t) => shoot(
        t,
        'flow_progress_popup_stale',
        rolloutEditor(FlowPipelineVm(run: rolloutStale()), open: true),
      ),
    );
  });

  group('the flow editor', () {
    testWidgets(
      'the pipeline button beside Validate, with its tooltip',
      (t) => shoot(
        t,
        'flow_progress_editor',
        rolloutEditor(running()),
        hover: find.byType(FlowPipelineButton),
      ),
    );
    testWidgets(
      'a flow without steps: the button is off and says why',
      (t) => shoot(
        t,
        'flow_progress_editor_off',
        rolloutEditor(const FlowPipelineVm(run: FlowRunVm(steps: []))),
        hover: find.byType(FlowPipelineButton),
      ),
    );
    testWidgets(
      'after a click on a pill: the popup closed, its block selected',
      (t) => shoot(
        t,
        'flow_progress_selected',
        rolloutEditor(
          running(selected: 'back_up_config'),
          selected: 'backup_step',
        ),
      ),
    );
  });

  group('the pipeline popup', () {
    testWidgets(
      'a run in progress, columns from the graph',
      (t) =>
          shoot(t, 'flow_progress_popup', rolloutEditor(running(), open: true)),
    );
    testWidgets(
      'at 1024 px: the steps scroll sideways',
      (t) => shoot(
        t,
        'flow_progress_popup_1024',
        rolloutEditor(running(), open: true),
        size: narrow,
      ),
    );
    testWidgets(
      'named stages: titled columns',
      (t) => shoot(
        t,
        'flow_progress_popup_stages',
        rolloutEditor(running(named: true), open: true),
      ),
    );
    testWidgets(
      'the repeat step open to its instances',
      (t) => shoot(
        t,
        'flow_progress_popup_matrix',
        rolloutEditor(running(open: 'configure_brokers'), open: true),
      ),
    );
    testWidgets(
      'a step of an instance with a list open to its copies, items as labels',
      (t) => shoot(
        t,
        'flow_progress_popup_copies',
        rolloutEditor(
          FlowPipelineVm(run: rolloutCopies(), open: 'configure_brokers'),
          open: true,
        ),
      ),
    );
    testWidgets(
      'the step of the selected block is marked',
      (t) => shoot(
        t,
        'flow_progress_popup_selected',
        rolloutEditor(
          running(selected: 'back_up_config'),
          open: true,
          selected: 'backup_step',
        ),
      ),
    );
    testWidgets(
      'a hover on a pill shows its message',
      (t) => shoot(
        t,
        'flow_progress_popup_hover',
        rolloutEditor(at(4), open: true),
        hover: pill('Fetch firmware'),
      ),
    );
    testWidgets(
      'a short pipeline: a narrow popup',
      (t) => shoot(
        t,
        'flow_progress_popup_short',
        rolloutEditor(FlowPipelineVm(run: shortRun()), open: true),
      ),
    );
    testWidgets(
      'a short pipeline at 1024 px',
      (t) => shoot(
        t,
        'flow_progress_popup_short_1024',
        rolloutEditor(FlowPipelineVm(run: shortRun()), open: true),
        size: narrow,
      ),
    );
    testWidgets(
      'a long pipeline, a repeat of 16 open: it scrolls both ways',
      (t) => shoot(
        t,
        'flow_progress_popup_long',
        rolloutEditor(
          FlowPipelineVm(run: manySteps(), open: manyRepeat),
          open: true,
        ),
      ),
    );
    testWidgets(
      'a hover on a row of the repeat says a click opens its block',
      (t) => shoot(
        t,
        'flow_progress_popup_row_hover',
        rolloutEditor(
          FlowPipelineVm(run: manySteps(), open: manyRepeat),
          open: true,
        ),
        hover: find.byKey(const ValueKey('step-row-$manyRepeat-2')),
      ),
    );
    testWidgets(
      'a long pipeline at 1024 px',
      (t) => shoot(
        t,
        'flow_progress_popup_long_1024',
        rolloutEditor(
          FlowPipelineVm(run: manySteps(), open: manyRepeat),
          open: true,
        ),
        size: narrow,
      ),
    );
  });

  group('a run in time, in the popup', () {
    for (var moment = 1; moment <= 5; moment++) {
      testWidgets(
        'moment $moment',
        (t) => shoot(
          t,
          'flow_progress_run_$moment',
          rolloutEditor(at(moment), open: true),
        ),
      );
    }
  });
}
