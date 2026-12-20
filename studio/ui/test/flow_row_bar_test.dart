import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/flows/flow_progress.dart';
import 'package:ui/flows/flow_row_bar.dart';
import 'package:ui/flows/flow_step_pill.dart';

import 'frames/harness.dart';

/// The row bar of a `repeat`'s row and the rows of a repeated step in the
/// pipeline (flow-editor.md §20, spec 06 0.2.44): each asks for a row by
/// its number.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<List<int>> bar(WidgetTester t, FlowRowBarVm vm) async {
    final asked = <int>[];
    t.view.physicalSize = const Size(1440, 200);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(frame(FlowRowBar(vm: vm, onRow: asked.add)));
    return asked;
  }

  testWidgets('previous, next and a number typed ask for that row', (t) async {
    final asked = await bar(
      t,
      const FlowRowBarVm(
        repeat: 'brokers',
        row: 3,
        label: 'edge-03',
        count: 16,
        state: RowRunStateVm.running,
      ),
    );
    expect(find.text('Row 3 · edge-03'), findsOneWidget);
    expect(find.text('of 16'), findsOneWidget);
    expect(find.text('Running'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('row-bar-previous')));
    await t.tap(find.byKey(const ValueKey('row-bar-next')));
    await t.enterText(find.byKey(const ValueKey('row-bar-number')), '12');
    await t.testTextInput.receiveAction(TextInputAction.done);
    expect(asked, [2, 4, 12]);

    // a row past the count is not asked for; the field shows the row again
    await t.enterText(find.byKey(const ValueKey('row-bar-number')), '16');
    await t.testTextInput.receiveAction(TextInputAction.done);
    expect(asked, [2, 4, 12]);
    expect(find.text('3'), findsOneWidget);
  });

  testWidgets('the field follows the row the store shows', (t) async {
    const at3 = FlowRowBarVm(
      repeat: 'brokers',
      row: 3,
      count: 16,
      state: RowRunStateVm.running,
    );
    await bar(t, at3);
    await t.pumpWidget(
      frame(
        const FlowRowBar(
          vm: FlowRowBarVm(
            repeat: 'brokers',
            row: 4,
            count: 16,
            state: RowRunStateVm.waiting,
          ),
        ),
      ),
    );
    final field = t.widget<TextField>(
      find.byKey(const ValueKey('row-bar-number')),
    );
    expect(field.controller!.text, '4');
  });

  testWidgets('row 0 has no previous; the last row no next', (t) async {
    final first = await bar(
      t,
      const FlowRowBarVm(
        repeat: 'brokers',
        row: 0,
        count: 1,
        state: RowRunStateVm.stopped,
      ),
    );
    expect(find.text('Row 0'), findsOneWidget);
    expect(find.text(S.current.rowBarStopped), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('row-bar-previous')));
    await t.tap(find.byKey(const ValueKey('row-bar-next')));
    expect(first, isEmpty);
  });

  testWidgets('a count not known: next stays on', (t) async {
    final asked = await bar(
      t,
      const FlowRowBarVm(
        repeat: 'brokers',
        row: 5,
        state: RowRunStateVm.waiting,
      ),
    );
    expect(find.textContaining('of '), findsNothing);
    await t.tap(find.byKey(const ValueKey('row-bar-next')));
    expect(asked, [6]);
  });

  testWidgets('a line of an open repeated step asks for its row', (t) async {
    final rows = <int>[];
    final taps = <String>[];
    await t.pumpWidget(
      frame(
        Center(
          child: FlowStepPill(
            vm: const FlowStepVm(
              id: 'r/work',
              title: 'Configure',
              state: FlowStepStateVm.running,
              instances: [
                FlowStepInstanceVm(
                  row: 0,
                  state: FlowStepStateVm.done,
                  label: 'edge-00',
                ),
                FlowStepInstanceVm(row: 1, state: FlowStepStateVm.running),
              ],
            ),
            open: true,
            onTap: () => taps.add('pill'),
            onRow: rows.add,
          ),
        ),
      ),
    );
    await t.tap(find.byKey(const ValueKey('step-row-r/work-1')));
    expect(rows, [1]);
    expect(taps, isEmpty);
    await t.tap(find.text('Configure'));
    expect(taps, ['pill']);
  });
}
