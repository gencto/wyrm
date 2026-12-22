import 'package:business/redux/live/actions/set_live_values_action.dart';
import 'package:business/wyrm/decode/flow_def.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:business/wyrm/flow_each.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/live_value.dart';
import 'package:ui/flows/each_section.dart';
import 'package:ui/flows/flow_pipeline_button.dart';
import 'package:ui/flows/flow_pipeline_view.dart';
import 'package:ui/flows/flow_row_bar.dart';

import 'support/flow_app.dart';

/// List expansion at deploy in the editor (flow-editor.md §31): the
/// `Each` section of an instance writes `each` and the wires of its
/// copies, the block shows one copy, and the steps of the copies are one
/// row of the pipeline that opens the block as a copy runs it.
void main() {
  setUp(() => S.load(const Locale('en')));

  Finder key(String k) => find.byKey(ValueKey(k));

  /// `tank` with a wire out of its instance `h1`.
  Map<String, Object?> wired({Object? each}) {
    final d = tankDef();
    return {
      ...d,
      'nodes': {
        ...(d['nodes']! as Map<String, Object?>),
        'h1': {'type': 'block:half', 'each': ?each},
        'seen': {'type': 'hub'},
      },
      'edges': [
        ...(d['edges']! as List<Object?>),
        [if (each == null) 'h1.y' else 'h1/1.y', 'seen.in'],
      ],
      'layout': {
        ...(d['layout']! as Map<String, Object?>),
        'seen': [940, 560],
      },
    };
  }

  List<Object?> edgesOf(FlowApp app) =>
      (defJsonOf(app.store.state.flowEditor.draft!, 0)['edges']! as List)
          .where((e) => '$e'.contains('h1'))
          .toList();

  testWidgets('the wires of two copies into one input: the chip of one '
      'unbinds it alone', (t) async {
    final d = wired(
      each: {
        'items': ['edge', 'plant'],
      },
    );
    final app = FlowApp(
      def: {
        ...d,
        'edges': [
          ...(tankDef()['edges']! as List<Object?>),
          ['h1/1.y', 'seen.in.0'],
          ['h1/0.y', 'seen.in.0'],
        ],
      },
    );
    await app.pump(t);
    List<Object?> into() => [
      for (final e in edgesOf(app))
        if (e case [final from, 'seen.in.0']) from,
    ];
    expect(into(), ['h1/1.y', 'h1/0.y']);

    final chip = key('wire-h1/1-seen/null');
    await t.tap(chip);
    await t.pump(const Duration(milliseconds: 50));
    await t.tap(chip);
    await app.settle(t);
    expect(into(), ['h1/0.y']);
    expect(chip, findsNothing, reason: 'one wire: the plain line');
    await app.leave(t);
  });

  testWidgets('the section switches the list on, adds pasted lines, moves '
      'an item with its wire; the block shows a copy', (t) async {
    final app = FlowApp(def: wired());
    await app.pump(t);
    await app.select(t, 'h1');
    expect(find.byType(EachSection), findsOneWidget);
    expect(find.text(S.current.eachOffNote), findsOneWidget);
    expect(key('copies-h1'), findsNothing);

    await t.tap(key('each-on'));
    await app.settle(t);
    expect(eachOf(app.store.state.flowEditor.draft!.blocks['h1']), isNotNull);
    expect(edgesOf(app), [
      ['sum.out', 'h1.x'],
      ['h1/0.y', 'seen.in'],
    ]);
    // no item yet: the wire names a copy that is not there
    expect(find.text(S.current.eachDangling(1)), findsOneWidget);
    expect(find.text('×0'), findsOneWidget);

    await t.enterText(key('each-add'), 'edge\nplant-1, hq.eu');
    await t.tap(key('each-add-button'));
    await app.settle(t);
    expect(find.text('×3'), findsOneWidget);
    expect(find.text('0 · edge'), findsOneWidget);
    expect(find.text(S.current.eachDangling(1)), findsNothing);

    // the item of the wired copy moves down: the wire follows it
    await t.tap(key('each-down-0'));
    await app.settle(t);
    expect(edgesOf(app).last, ['h1/1.y', 'seen.in']);
    expect(find.text('0 · plant-1'), findsOneWidget);

    await t.tap(key('copy-next-h1'));
    await app.settle(t);
    expect(find.text('1 · edge'), findsOneWidget);
    expect(app.store.state.flowEditor.shownCopies.unlock, {'h1': 1});

    // what the engine would refuse is said under the item
    await t.enterText(key('each-item-2'), 'hq/eu');
    await app.settle(t);
    expect(find.text(S.current.eachItemIllegal), findsOneWidget);

    await t.tap(key('each-remove-1'));
    await app.settle(t);
    expect(edgesOf(app), [
      ['sum.out', 'h1.x'],
    ]);
    await app.leave(t);
  });

  testWidgets('a flow read with each: Open inside opens the copy shown, '
      'under the bar of a copy', (t) async {
    final app = FlowApp(
      def: wired(
        each: {
          'items': ['edge', 'plant-1'],
        },
      ),
    );
    await app.pump(t);
    expect(find.text('×2'), findsOneWidget);
    await t.tap(key('copy-next-h1'));
    await app.settle(t);
    // the inside view's port blocks overflow (a known fault of the canvas)
    app.tolerateOverflow();
    await t.tap(key('open-h1'));
    await app.settle(t);
    final bar = t.widget<FlowRowBar>(find.byType(FlowRowBar)).vm;
    expect((bar.copy, bar.row, bar.label, bar.count), (true, 1, 'plant-1', 2));
    expect(find.text('Copy 1 · plant-1'), findsOneWidget);
    expect(find.text(S.current.rowBarEditsAllCopies), findsOneWidget);
    await app.leave(t);
  });

  testWidgets('the steps of the copies are one pill; a copy opens the '
      'block as it runs it', (t) async {
    final d = wired(
      each: {
        'items': ['edge', 'plant-1'],
      },
    );
    final blocks = d['blocks']! as Map<String, Object?>;
    final half = blocks['half']! as Map<String, Object?>;
    final app = FlowApp(
      def: {
        ...d,
        'blocks': {
          'half': {
            ...half,
            'nodes': {
              ...(half['nodes']! as Map<String, Object?>),
              'work': {'type': 'step', 'id': 'work', 'title': 'Halve'},
            },
          },
        },
      },
    );
    await app.pump(t);
    await t.tap(find.byType(FlowPipelineButton));
    await app.settle(t);
    app.store.dispatchSync(
      SetLiveValuesAction({
        '${app.flowKey}/progress/main': LiveValue(
          time: DateTime.now().toUtc(),
          value: plainValueOf({
            'pipeline': 'main',
            'run': 2,
            'state': 'running',
            'start': DateTime.now().toUtc().microsecondsSinceEpoch,
            'steps': {
              'h1/0/work': {'state': 'done'},
              'h1/1/work': {'state': 'running'},
            },
          }),
        ),
      }),
    );
    await app.settle(t);
    expect(
      find.descendant(
        of: find.byType(FlowPipelineView),
        matching: find.text('Halve'),
      ),
      findsOneWidget,
    );
    expect(find.text(S.current.flowStepCount(1, 2)), findsOneWidget);

    await t.tap(find.text('Halve'));
    await app.settle(t);
    expect(find.text('Copy 0 · edge'), findsOneWidget);
    app.tolerateOverflow();
    await t.tap(find.text('Copy 1 · plant-1'));
    await app.settle(t);
    final frame = app.store.state.flowEditor.frames.single;
    expect((frame.instance, frame.row), ('h1', 1));
    expect(find.byType(FlowRowBar), findsOneWidget);
    await app.leave(t);
  });
}
