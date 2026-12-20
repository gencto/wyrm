import 'package:app/connectors/flows_page_connector.dart';
import 'package:business/redux/live/actions/set_live_values_action.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/flow_step.dart';
import 'package:models/live_value.dart';
import 'package:ui/flows/flow_pipeline_button.dart';
import 'package:ui/flows/flow_pipeline_view.dart';
import 'package:ui/flows/flow_step_bar.dart';
import 'package:ui/flows/flow_step_pill.dart';
import 'package:ui/pages/flows_page.dart';

import 'support/flow_app.dart' show FlowApp, tankDef;
import 'support/flows_fixture.dart';
import 'support/screen_app.dart';

/// The steps of a flow and its last run, live (ADR 0076): the Flows list
/// draws a bar where a flow has steps and the column only while one has;
/// the editor's pipeline button is off without steps, opens the popup with
/// them, and a pill selects its block.
void main() {
  setUp(() => S.load(const Locale('en')));

  const steps = IListConst([
    FlowStep(name: 'backup', title: 'Back up', block: 'backup'),
    FlowStep(name: 'notify', title: 'Notify', block: 'notify', column: 1),
  ]);

  /// The hover of a step: its title, then its state.
  Finder tip(String title, String state) => find.byWidgetPredicate(
    (w) => w is Tooltip && (w.message ?? '').startsWith('$title\n$state'),
  );

  LiveValue progress(Map<String, Object?> run) =>
      LiveValue(time: DateTime.now().toUtc(), value: plainValueOf(run));

  final running = {
    'pipeline': 'main',
    'run': 7,
    'state': 'running',
    'start': DateTime.now().toUtc().microsecondsSinceEpoch,
    'steps': {
      'backup': {'state': 'done'},
      'notify': {'state': 'running'},
    },
  };

  group('Flows', () {
    Future<ScreenApp> shown(WidgetTester t, {bool withSteps = true}) async {
      final app = ScreenApp();
      await app.logIn(t);
      app.put((s) {
        final f = withFlows(s);
        return withSteps
            ? f.copyWith.flows(
                table: f.flows.table.update(
                  'heat',
                  (h) => h.copyWith(steps: steps),
                ),
              )
            : f;
      });
      await app.pump(t, const FlowsPageConnector());
      return app;
    }

    Finder bars() => find.descendant(
      of: find.byType(FlowsPage),
      matching: find.byType(FlowStepBar),
    );

    testWidgets('no flow has steps: no Progress column', (t) async {
      final app = await shown(t, withSteps: false);
      expect(bars(), findsNothing);
      expect(find.text(S.current.colProgress), findsNothing);
      await app.leave(t);
    });

    testWidgets('a flow with steps has a bar, the others an empty cell; '
        'its run comes live and the hover names the step', (t) async {
      final app = await shown(t);
      expect(find.text(S.current.colProgress), findsWidgets);
      // one bar, before any progress: its steps not known yet
      expect(bars(), findsOneWidget);
      expect(tip('Back up', S.current.stateUnknown), findsOneWidget);

      app.store.dispatchSync(
        SetLiveValuesAction({
          '$plant/dataflows/heat/progress/main': progress(running),
        }),
      );
      await app.settle(t);
      expect(tip('Back up', S.current.flowStepDone), findsOneWidget);
      expect(tip('Notify', S.current.flowStepRunning), findsOneWidget);
      await app.leave(t);
    });
  });

  group('the editor', () {
    Map<String, Object?> withStepsDef() {
      final d = tankDef();
      return {
        ...d,
        'nodes': {
          ...(d['nodes']! as Map<String, Object?>),
          'backup': {'type': 'step', 'id': 'backup', 'title': 'Back up'},
          'notify': {'type': 'step', 'id': 'notify', 'title': 'Notify'},
        },
        'edges': [
          ...(d['edges']! as List<Object?>),
          ['backup.state', 'notify.running'],
        ],
      };
    }

    FlowPipelineButton button(WidgetTester t) =>
        t.widget<FlowPipelineButton>(find.byType(FlowPipelineButton));

    testWidgets('a flow without steps: the pipeline button is off', (t) async {
      final app = FlowApp();
      await app.pump(t);
      expect(button(t).onPressed, isNull);
      expect(find.byTooltip(S.current.flowPipelineNone), findsOneWidget);
      await app.leave(t);
    });

    testWidgets('with steps: the button opens the popup; a pill selects its '
        'block and closes it; the run comes live', (t) async {
      final app = FlowApp(def: withStepsDef());
      await app.pump(t);
      expect(button(t).onPressed, isNotNull);
      expect(
        app.store.state.live.watched.keys,
        contains('${app.flowKey}/progress/*'),
      );

      await t.tap(find.byType(FlowPipelineButton));
      await app.settle(t);
      expect(find.byType(FlowPipelineView), findsOneWidget);
      expect(app.store.state.flowEditor.pipelineOpen, isTrue);

      app.store.dispatchSync(
        SetLiveValuesAction({
          '${app.flowKey}/progress/main': progress(running),
        }),
      );
      await app.settle(t);
      expect(
        find.descendant(
          of: find.byType(FlowPipelineView),
          matching: find.textContaining('7'),
        ),
        findsWidgets,
      );

      await t.tap(
        find.descendant(
          of: find.byType(FlowStepPill),
          matching: find.text('Back up'),
        ),
      );
      await app.settle(t);
      expect(find.byType(FlowPipelineView), findsNothing);
      expect(app.store.state.flowEditor.selectedBlock, 'backup');
      await app.leave(t);
      // closed: its progress is let go
      expect(
        app.store.state.live.watched.keys,
        isNot(contains('${app.flowKey}/progress/*')),
      );
    });
  });
}
