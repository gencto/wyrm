// What the assistant made in Studio, in its conversation (ADR 0058,
// amendment 2): the cards of its drafts, the places it proposes, and the
// switch of what it may read.
import 'package:app/connectors/assistant_page_connector.dart';
import 'package:app/navigation/app_router.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/accept_draft_action.dart';
import 'package:business/redux/tasks/actions/offer_place_action.dart';
import 'package:business/redux/tasks/actions/refuse_task_draft_action.dart';
import 'package:business/wyrm/drafts/draft_answer.dart';
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_source.dart';
import 'package:models/refused_draft.dart';
import 'package:models/workspace.dart';
import 'package:ui/inputs/switch_row.dart';
import 'package:ui/theme/common.dart';

import '../../business/test/support/drafts.dart'
    show draftJson, pageChange, take;
import 'support/assistant_app.dart';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  // one for the whole program: the actions that go somewhere name it
  var routed = false;
  void router(AssistantApp app) {
    if (!routed) {
      routed = true;
      createAppRouter(app.store);
    }
  }

  const source = DraftSource.chat(link: AssistantApp.agent, task: 't-1');

  Future<String> draft(WidgetTester t, AssistantApp app) async {
    final answer = await t.runAsync(
      () => take(
        app.store,
        draftJson(
          [
            {'kind': 'project', 'base': null, 'title': 'Energy'},
            pageChange('Energy'),
          ],
          project: 'energy',
          title: 'An energy\u202e project',
        ),
        source,
      ),
    );
    expect(answer, isA<DraftTaken>(), reason: '${answer?.faults}');
    return (answer! as DraftTaken).id;
  }

  testWidgets('a draft waits, is reviewed and accepted', (tester) async {
    final app = AssistantApp()..task('t-1', planRecord(state: 'done'));
    await app.pump(tester, selected: 't-1');
    expect(find.text('Review'), findsNothing);

    final id = await draft(tester, app);
    await app.settle(tester);
    // the model's words in quotes, a character nobody sees as its code
    expect(find.textContaining('“An energy'), findsOneWidget);
    expect(find.textContaining('\u202e'), findsNothing);
    expect(find.text('New project'), findsOneWidget);
    expect(find.text('Nothing changes before you accept it.'), findsOneWidget);

    router(app);
    await tester.ensureVisible(find.text('Review'));
    await tester.tap(find.text('Review'));
    await app.settle(tester);
    expect(app.store.state.drafts.selected, id);
    expect(app.store.state.views.projects, isEmpty);

    await tester.runAsync(
      () => app.store.dispatchAndWait(AcceptDraftAction(id)),
    );
    await app.settle(tester);
    expect(find.text('Accepted'), findsOneWidget);
    expect(find.text('Review'), findsNothing);
    expect(find.text('Show the draft'), findsOneWidget);
  });

  testWidgets('a refused draft shows why, the worst first', (tester) async {
    final app = AssistantApp()..task('t-1', planRecord(state: 'done'));
    await app.pump(tester, selected: 't-1');
    app.store.dispatchSync(
      RefuseTaskDraftAction(
        't-1',
        RefusedDraft(
          title: 'Bigger numbers',
          faults: [
            const DraftFault(level: .warn, text: 'late'),
            for (var i = 0; i < 5; i++)
              DraftFault(level: .bad, text: 'fault $i'),
          ].lock,
        ),
      ),
    );
    await app.settle(tester);
    expect(find.text('Not taken'), findsOneWidget);
    expect(find.text('fault 3'), findsOneWidget);
    expect(find.text('late'), findsNothing);
    expect(find.text('2 more'), findsOneWidget);
    expect(find.text('Review'), findsNothing);
  });

  testWidgets('a place opens only when its button is pressed, also in the '
      'drawer', (tester) async {
    final app = AssistantApp()..task('t-1', planRecord(state: 'done'));
    await app.pump(tester, selected: 't-1');
    const node = 'wy/central/downstream/modbus/tcp';
    app.store
      ..dispatchSync(OfferPlaceAction('t-1', const NodePlace(node)))
      ..dispatchSync(
        OfferPlaceAction('t-1', const WorkspacePlace(Workspace.history)),
      );
    await app.settle(tester);
    expect(app.store.state.nodes.selectedNode, isNot(node));
    expect(find.text('Open History'), findsOneWidget);

    router(app);
    await tester.pumpWidget(
      StoreProvider<AppState>(
        store: app.store,
        child: MaterialApp(
          theme: darkTheme(),
          localizationsDelegates: const [S.delegate],
          home: const Scaffold(body: AssistantDrawerConnector()),
        ),
      ),
    );
    await app.settle(tester);
    await tester.ensureVisible(find.text('Open $node'));
    await tester.tap(find.text('Open $node'));
    await app.settle(tester);
    expect(app.store.state.nodes.selectedNode, node);
  });

  testWidgets('the person lets the assistant read their projects, or not', (
    tester,
  ) async {
    final app = AssistantApp()..task('t-1', planRecord(state: 'done'));
    await app.pump(tester, selected: 't-1');
    await tester.tap(find.text('What it may do'));
    await app.settle(tester);
    expect(
      find.textContaining("go to the model's provider"),
      findsOneWidget,
    );
    expect(app.store.state.assistant.readsProjects, isTrue);
    await tester.ensureVisible(find.byType(AppSwitch));
    await tester.tap(find.byType(AppSwitch));
    await app.settle(tester);
    expect(app.store.state.assistant.readsProjects, isFalse);
    expect(tester.widget<AppSwitch>(find.byType(AppSwitch)).value, isFalse);
  });
}
