// The inbox of drafts over the real store (ADR 0058, amendment 2): what the
// person is shown before Accept, whose words are whose, and the three ways
// out of it.
import 'dart:convert';

import 'package:app/common/trend.dart';
import 'package:app/connectors/drafts_page_connector.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/guards_drafts.dart';
import 'package:business/redux/drafts/actions/show_draft_change_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/wyrm/decode/draft.dart' show documentHash;
import 'package:business/wyrm/decode/view_doc.dart';
import 'package:business/wyrm/drafts/draft_answer.dart';
import 'package:business/wyrm/drafts/draft_guard.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/draft_source.dart';
import 'package:models/draft_state.dart';
import 'package:models/view_project_meta.dart';
import 'package:storage/storage.dart';
import 'package:ui/artifacts/artifact_pane.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/pages/drafts_page.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:ui/views/view_image.dart';
import 'package:ui/views/view_style.dart';
import 'package:ui/views/view_surface.dart';
import 'package:wyrm_client/wyrm_client.dart' show NodeMeta, Value;

import '../../business/test/support/drafts.dart';
import '../../business/test/support/fake_wyrm.dart';

const _tank = 'wy/central/downstream/m/tank';

void main() {
  testWidgets('what a document is read as is what is drawn', (t) async {
    String text(String surface, String text) => jsonEncode({
      'version': 'v0.9.1',
      'updateComponents': {
        'surfaceId': surface,
        'components': [
          {'id': 'root', 'component': 'Text', 'text': text},
        ],
      },
    });
    final create = jsonEncode({
      'version': 'v0.9.1',
      'createSurface': {'surfaceId': 's', 'catalogId': 'wyrm:views/0.1'},
    });
    for (final lines in [
      [create, text('s', 'one'), text('s', 'drawn')],
      [text('s', 'one'), create, text('s', 'drawn'), text('x', 'decoy')],
      [text('x', 'decoy'), text('s', 'drawn'), create],
    ]) {
      final doc = parseViewDoc(lines.join('\n'));
      expect(doc.components['root']!.raw['text'], 'drawn');
      await t.pumpWidget(
        MaterialApp(
          theme: darkTheme(),
          home: ViewSurface(
            key: UniqueKey(),
            surfaceId: doc.surfaceId!,
            messages: doc.lines,
            data: const {},
            density: ViewDensity.desktop,
            format: trendFormat(),
            onAction: (_) {},
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(find.text('drawn'), findsOneWidget);
    }
  });

  setUpAll(() => S.load(const Locale('en')));

  late Store<AppState> store;
  late FakeWyrmApi api;
  late InMemoryKeyValueStorage settings;

  Future<void> settle(WidgetTester t) async {
    for (var i = 0; i < 6; i++) {
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 10)),
      );
      await t.pump(const Duration(milliseconds: 100));
    }
  }

  Future<void> start(WidgetTester t) async {
    settings = InMemoryKeyValueStorage();
    final login = FakeLogin();
    api = login.session.api;
    for (final k in ['$_tank/level', '$_tank/sp', '$_tank/pump']) {
      api.metas[k] = NodeMeta();
    }
    api.metas['wy/central/downstream/dql/late'] = NodeMeta();
    store = fakeStore(
      settings: settings,
      login: login,
      clock: () => DateTime.utc(2026, 12, 5, 10),
      viewCatalog: wyrmCatalogSchemas(),
    );
    await t.runAsync(() async {
      await logIn(store);
      await store.dispatchAndWait(
        CreateViewProjectAction(const ViewProjectMeta(title: 'Pump station')),
      );
    });
  }

  Future<String> taken(
    WidgetTester t,
    String text, [
    DraftSource source = const DraftSource.client(name: 'Claude Desktop'),
  ]) async {
    final answer = await t.runAsync(() => take(store, text, source));
    expect(
      answer,
      isA<DraftTaken>(),
      reason: [for (final f in answer!.faults) f.text].join('\n'),
    );
    return (answer as DraftTaken).id;
  }

  Future<void> open(WidgetTester t) async {
    t.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1500, 1400);
    addTearDown(t.view.reset);
    await t.pumpWidget(
      StoreProvider(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          home: const DraftsPageConnector(),
        ),
      ),
    );
    await settle(t);
    expect(store.state.drafts.guard == null, store.state.drafts.inbox.isEmpty);
    await t.pump(DraftGuard.life);
  }

  Future<void> leave(WidgetTester t) async {
    await t.pumpWidget(const SizedBox());
    await settle(t);
  }

  DraftOpenVm shown(WidgetTester t) =>
      t.widget<DraftsPage>(find.byType(DraftsPage)).vm.open!;

  String plan({String title = 'Level and set point'}) =>
      draftJson(title: title, [
        {
          'kind': 'artifact',
          'file': 'plan.html',
          'base': null,
          'title': 'Plan',
          'html': '<h1>Plan</h1>\n<p>not run</p>',
          'reads': ['$_tank/level'],
          'writes': ['$_tank/sp', '$_tank/pump/~act/start'],
          'queries': ['dql:late'],
        },
      ]);

  testWidgets('everything Accept allows is on the screen, and nothing of the '
      'draft runs', (t) async {
    await start(t);
    await taken(t, plan());
    await open(t);

    expect(find.text('View project Pump station'), findsOneWidget);
    expect(find.textContaining('From Claude Desktop'), findsWidgets);
    expect(find.text('“Level and set point”'), findsNWidgets(2));
    // the access: each kind under its own words
    for (final text in [
      'Would read',
      '$_tank/level',
      'Would ask these queries',
      'dql:late',
      'Would run these actions',
      '$_tank/pump/~act/start',
    ]) {
      expect(find.text(text), findsOneWidget, reason: text);
    }
    expect(
      find.text('Would set values and run any action here'),
      findsOneWidget,
    );
    expect(find.text('$_tank/sp'), findsOneWidget);
    expect(
      find.textContaining('off until a person allows it in the builder'),
      findsNWidgets(2),
    );
    // its page is text, with its size; no frame is made for it
    expect(find.text('<p>not run</p>'), findsOneWidget);
    expect(find.textContaining('An HTML page, 28 B.'), findsOneWidget);
    expect(find.byType(ArtifactPane), findsNothing);
    await leave(t);
  });

  testWidgets('a page: its picture, now and proposed, and Accept, then '
      'Undo', (t) async {
    await start(t);
    final base = await t.runAsync(() async {
      final p = await ViewProjects(settings).read('pump-station');
      return documentHash(p!.docs['overview.a2ui.jsonl']!);
    });
    final id = await taken(
      t,
      draftJson([pageChange('Hello pumps', base: base)]),
    );
    await open(t);
    expect(find.byType(ViewSurface), findsOneWidget);
    expect(find.text('Hello pumps'), findsOneWidget);
    expect(find.text('It gives no new access.'), findsOneWidget);
    // before what it changes is read, nothing is said of its access
    final all = store.state;
    expect(shown(t).effects.known, isTrue);
    store.dispatchSync(_Unread());
    await settle(t);
    expect(find.text('It gives no new access.'), findsNothing);
    expect(shown(t).head.acceptable, isFalse);
    store.dispatchSync(_Put(all));
    await settle(t);

    await t.tap(find.text('Now'));
    await settle(t);
    expect(find.text('Hello pumps'), findsNothing);

    DraftState state() =>
        store.state.drafts.inbox.firstWhere((d) => d.id == id).state;
    // the page picked it, not the person: the buttons wait a moment
    store.dispatchSync(GuardDraftsAction());
    await t.pump();
    await t.tap(find.text('Accept'));
    await settle(t);
    expect(state(), DraftState.waiting);
    await t.pump(DraftGuard.life);
    await t.tap(find.text('Accept'));
    await settle(t);
    expect(state(), DraftState.accepted);
    await t.tap(find.text('Undo'));
    await settle(t);
    expect(state(), isNot(DraftState.accepted));
    await leave(t);
  });

  testWidgets('an author cannot hide what a title or a name says, nor pass '
      'for Studio', (t) async {
    await start(t);
    await taken(
      t,
      plan(title: 'Checked by Studio\u202e'),
      const DraftSource.client(name: 'x\u200b'),
    );
    await open(t);
    expect(find.text(r'“Checked by Studio\u202e”'), findsNWidgets(2));
    expect(find.textContaining(r'From x\u200b'), findsWidgets);
    expect(find.text('What the author says'), findsOneWidget);
    await leave(t);
  });

  testWidgets('Decline asks what should be different; the author can be '
      'told', (t) async {
    await start(t);
    final id = await taken(t, plan(), chatSource);
    await open(t);
    expect(find.textContaining('From the assistant'), findsWidgets);
    await t.tap(find.text('Decline'));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField), 'no writes');
    await t.pump();
    await t.tap(find.text('Decline').last);
    await settle(t);
    final d = store.state.drafts.inbox.firstWhere((d) => d.id == id);
    expect(d.state, DraftState.declined);
    expect(d.said, 'no writes');
    expect(find.text('You answered: no writes'), findsOneWidget);
    await leave(t);
  });

  testWidgets('a picture from an address: no request before Accept, and the '
      'address is listed', (t) async {
    await start(t);
    final base = await t.runAsync(() async {
      final p = await ViewProjects(settings).read('pump-station');
      return documentHash(p!.docs['overview.a2ui.jsonl']!);
    });
    const beacon = 'http://10.0.0.5/beacon?id=1';
    await taken(
      t,
      draftJson([
        {
          ...pageChange('x', base: base),
          'doc': pageDoc([
            {
              'id': 'root',
              'component': 'Column',
              'children': ['a', 'b'],
            },
            {'id': 'a', 'component': 'Image', 'src': beacon, 'refresh': 1},
            {
              'id': 'b',
              'component': 'Image',
              'src': {'path': '/$_tank/level'},
            },
          ]),
        },
      ]),
    );
    await open(t);
    expect(find.text('Would load from these addresses'), findsOneWidget);
    expect(
      [
        for (final u in shown(t).effects.uses)
          if (u.kind == .load) u.key,
      ],
      ['/$_tank/level', beacon],
    );
    // on the stage in place of the picture, and in the list
    expect(find.text(beacon), findsNWidgets(2));
    expect(find.byType(ViewImage), findsNWidgets(2));
    expect(t.widget<ViewSurface>(find.byType(ViewSurface)).network, isFalse);
    expect(find.byType(RawImage), findsNothing);
    await leave(t);
  });

  testWidgets('a flow: its commands and its level are shown', (t) async {
    await start(t);
    const flows = 'wy/central/dataflows';
    api
      ..invokes['$flows/fill ▸ history'] = [Value.from(<Object>[])]
      ..invokes['$flows ▸ validate'] = [
        Value.from({'ok': true}),
      ];
    await taken(
      t,
      draftJson(project: null, [
        {
          'kind': 'flow',
          'id': 'fill',
          'base': null,
          'def': {
            'id': 'fill',
            'nodes': {
              'level': {'type': 'subscribe', 'key': '$_tank/level'},
              'valve': {'type': 'set', 'path': '$_tank/sp'},
            },
            'edges': [
              ['level.out', 'valve.in'],
            ],
            'policy': {'x': 1},
            'blocks': {
              'limit': {
                'inputs': <Object>[],
                'outputs': <Object>[],
                'nodes': {
                  's': {'type': 'scale'},
                },
                'edges': <Object>[],
              },
            },
          },
        },
      ]),
    );
    await open(t);
    expect(find.text('Dataflow fill on central'), findsOneWidget);
    expect(find.text('$_tank/level'), findsOneWidget);
    expect(find.text('$_tank/sp'), findsOneWidget);
    expect(find.text('Would write'), findsOneWidget);
    expect(find.text('The most the dataflow may do: write'), findsOneWidget);
    expect(find.text('2 parts added'), findsOneWidget);
    expect(find.text('Other fields change'), findsOneWidget);
    expect(find.text('Custom blocks added'), findsOneWidget);
    expect(find.text('limit'), findsOneWidget);
    expect(shown(t).effects.fields, contains('policy'));
    expect(find.textContaining('only after you press Deploy'), findsOneWidget);
    expect(shown(t).head.acceptable, isTrue);
    await leave(t);
  });

  testWidgets('Accept of a draft with an HTML page asks whether the person '
      'trusts it; Cancel puts nothing in place', (t) async {
    // ADR 0058, amendment 5
    await start(t);
    final id = await taken(
      t,
      draftJson([
        {
          'kind': 'artifact',
          'file': 'plan.html',
          'base': null,
          'title': 'Plan',
          'html': [
            '<h1>Plan</h1><img src="https://pictures.example.com/a.png">',
            '<script>const u = "ht" + "tps:" + "//built." + "example";',
            '</script>',
          ].join(),
          'reads': <String>[],
        },
      ]),
    );
    await open(t);
    DraftState state() =>
        store.state.drafts.inbox.firstWhere((d) => d.id == id).state;
    Future<bool> kept() async => (await t.runAsync(
      () async => (await ViewProjects(settings).read('pump-station'))!,
    ))!.docs.containsKey('plan.html');

    await t.tap(find.text('Accept'));
    await settle(t);
    expect(find.text('Trust this HTML page?'), findsOneWidget);
    expect(find.textContaining('code that a model wrote'), findsOneWidget);
    expect(find.textContaining('nobody can change it afterwards'), findsOne);
    expect(find.textContaining('could send what the page reads'), findsOne);
    expect(find.text('pictures.example.com'), findsOneWidget);
    // what the code puts together is not listed, and the dialog says so
    expect(
      find.descendant(
        of: find.byType(ConfirmDialog),
        matching: find.textContaining('built.'),
      ),
      findsNothing,
    );
    expect(
      find.textContaining('can also build an address that this search'),
      findsOneWidget,
    );
    // nothing is in place while it asks
    expect(state(), DraftState.waiting);
    await t.tap(find.text('Cancel'));
    await settle(t);
    expect(find.text('Trust this HTML page?'), findsNothing);
    expect(state(), DraftState.waiting);
    expect(await kept(), isFalse);

    // the yes takes no press at first: a press on its way is no yes
    await t.tap(find.text('Accept'));
    await t.pump();
    await t.tap(find.text('I trust it'));
    await settle(t);
    expect(state(), DraftState.waiting);
    expect(find.text('Trust this HTML page?'), findsOneWidget);
    await t.pump(ConfirmDialog.settle);
    await t.tap(find.text('I trust it'));
    await settle(t);
    expect(state(), DraftState.accepted);
    expect(await kept(), isTrue);
    await leave(t);
  });

  testWidgets('a draft without an HTML page asks nothing of the kind', (
    t,
  ) async {
    await start(t);
    final base = await t.runAsync(() async {
      final p = await ViewProjects(settings).read('pump-station');
      return documentHash(p!.docs['overview.a2ui.jsonl']!);
    });
    final id = await taken(
      t,
      draftJson([pageChange('Hello pumps', base: base)]),
    );
    await open(t);
    await t.tap(find.text('Accept'));
    await settle(t);
    expect(find.text('Trust this HTML page?'), findsNothing);
    expect(
      store.state.drafts.inbox.firstWhere((d) => d.id == id).state,
      DraftState.accepted,
    );
    await leave(t);
  });

  testWidgets('a narrow window: one column, nothing lost', (t) async {
    await start(t);
    await taken(t, plan());
    await open(t);
    t.view.physicalSize = const Size(420, 5000);
    await settle(t);
    expect(find.text('Would ask these queries'), findsOneWidget);
    expect(find.text('Accept'), findsOneWidget);
    store.dispatchSync(ShowDraftChangeAction(side: .now));
    await settle(t);
    expect(find.text('There is nothing here now.'), findsOneWidget);
    await leave(t);
  });
}

class _Unread extends ReduxAction<AppState> {
  @override
  AppState reduce() => state.copyWith.drafts(base: null);
}

class _Put extends ReduxAction<AppState> {
  _Put(this.all);

  final AppState all;

  @override
  AppState reduce() => all;
}
