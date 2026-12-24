// The inbox of drafts over the real store and Studio's storage (ADR 0058,
// amendment 2): what waits, what Accept writes, what Undo gives back.
import 'package:async_redux/async_redux.dart';
import 'package:business/persistor.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/accept_draft_action.dart';
import 'package:business/redux/drafts/actions/close_drafts_action.dart';
import 'package:business/redux/drafts/actions/decline_draft_action.dart';
import 'package:business/redux/drafts/actions/guards_drafts.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
import 'package:business/redux/drafts/actions/undo_draft_action.dart';
import 'package:business/redux/flow_editor/actions/load_flow_action.dart';
import 'package:business/redux/flow_editor/actions/new_flow_action.dart';
import 'package:business/redux/session/actions/log_out_action.dart';
import 'package:business/redux/view_editor/actions/close_view_editor_action.dart';
import 'package:business/redux/view_editor/actions/edit_view_draft_action.dart';
import 'package:business/redux/view_editor/actions/open_view_editor_action.dart';
import 'package:business/redux/view_editor/actions/select_view_part_action.dart';
import 'package:business/redux/view_editor/actions/undo_view_edit_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/wyrm/artifacts/artifact_page.dart';
import 'package:business/wyrm/decode/draft.dart';
import 'package:business/wyrm/decode/kept_draft.dart';
import 'package:business/wyrm/drafts/draft_answer.dart';
import 'package:business/wyrm/drafts/draft_base.dart';
import 'package:business/wyrm/drafts/draft_guard.dart';
import 'package:business/wyrm/drafts/draft_shown.dart';
import 'package:business/wyrm/flow_view/flow_view.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_hold.dart';
import 'package:models/draft_state.dart';
import 'package:models/draft_undo.dart';
import 'package:models/draft_use_kind.dart';
import 'package:models/json_value.dart';
import 'package:models/view_project_meta.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show NodeMeta, Sample, ValSample, Value;

import 'support/drafts.dart';
import 'support/fake_wyrm.dart';

void main() {
  late InMemoryKeyValueStorage settings;
  late Store<AppState> store;
  const id = 'pump-station';
  const file = 'overview.a2ui.jsonl';

  setUp(() async {
    settings = InMemoryKeyValueStorage();
    store = fakeStore(
      settings: settings,
      clock: () => DateTime.utc(2026, 12, 5, 10),
      viewCatalog: smallCatalog,
    );
    await store.dispatchAndWait(
      CreateViewProjectAction(
        const ViewProjectMeta(title: 'Pump station', description: 'old'),
      ),
    );
  });

  Future<StoredProject> kept([String project = id]) async =>
      (await ViewProjects(settings).read(project))!;
  Future<StoredProjectEntry> listed([String project = id]) async =>
      (await ViewProjects(settings).list()).firstWhere((e) => e.id == project);
  DraftShown shown() => SelectDrafts(store.state).shown!;
  DraftState stateOf(String draft) =>
      store.state.drafts.inbox.firstWhere((d) => d.id == draft).state;
  Future<String> hashOf(String name) async =>
      documentHash((await kept()).docs[name]!);

  Future<String> taken(List<Map<String, Object?>> changes) async {
    final answer = await take(store, draftJson(changes));
    expect(
      answer,
      isA<DraftTaken>(),
      reason: [for (final f in answer.faults) f.text].join('\n'),
    );
    return (answer as DraftTaken).id;
  }

  DraftTaken wentIn(DraftAnswer a) {
    expect(
      a,
      isA<DraftTaken>(),
      reason: [for (final f in a.faults) f.text].join('\n'),
    );
    return a as DraftTaken;
  }

  Future<void> select(String draft) =>
      store.dispatchAndWait(SelectDraftAction(draft));
  Future<void> accept(String draft, {bool replace = false}) =>
      store.dispatchAndWait(AcceptDraftAction(draft, replace: replace));

  /// A page and the project's name and labels, from what is kept now.
  Future<List<Map<String, Object?>>> whole(String text) async => [
    pageChange(text, base: await hashOf(file)),
    {
      'kind': 'project',
      'base': await hashOf((await kept()).manifest),
      'title': 'Pumps',
      'description': 'new',
      'tags': ['north'],
      'style': 'plant',
    },
  ];

  test('a draft waits and changes nothing', () async {
    final before = (await kept()).docs;
    final d = await taken(await whole('PROPOSED'));
    expect(d, 'd-1');
    expect(stateOf(d), DraftState.waiting);
    await select(d);
    expect(shown().made!.next.docs[file], contains('PROPOSED'));
    expect((await kept()).docs, before);
    expect((await listed()).title, 'Pump station');
  });

  test('a draft the person did not pick waits a moment for Accept; one they '
      'pick does not', () async {
    final d = await taken(await whole('PROPOSED'));
    final other = await taken([pageChange('OTHER', base: await hashOf(file))]);
    for (final shows in [
      SelectDraftAction.shown(d),
      SelectDraftAction(), // the page opened
    ]) {
      await store.dispatchAndWait(shows);
      await accept(d);
      await accept(d, replace: true);
      expect(stateOf(d), DraftState.waiting);
    }
    // an older moment that ends does not end a newer one
    await Future<void>.delayed(DraftGuard.life * .6);
    store.dispatchSync(GuardDraftsAction());
    await Future<void>.delayed(DraftGuard.life * .6);
    expect(store.state.drafts.guard, isNotNull);
    await Future<void>.delayed(DraftGuard.life * .6);
    expect(store.state.drafts.guard, isNull);
    // their own pick ends it
    await store.dispatchAndWait(SelectDraftAction.shown(other));
    await select(d);
    await accept(d);
    expect(stateOf(d), DraftState.accepted);
  });

  test('accepted with the builder closed: the store has it, and Undo gives '
      'back the texts, the name and every label', () async {
    final before = await kept();
    final d = await taken(await whole('PROPOSED'));
    await select(d);
    await accept(d);
    expect(stateOf(d), DraftState.accepted);
    expect((await kept()).docs[file], contains('PROPOSED'));
    var entry = await listed();
    expect(entry.title, 'Pumps');
    expect(entry.description, 'new');
    expect(entry.tags, ['north']);
    expect(entry.style, 'plant');
    expect(entry.versions, isEmpty);
    expect(entry.writes, isFalse);
    expect(shown().undo, DraftUndo.possible);

    await store.dispatchAndWait(UndoDraftAction(d));
    expect((await kept()).docs, before.docs);
    entry = await listed();
    expect(entry.title, 'Pump station');
    expect(entry.description, 'old');
    expect(entry.tags, isEmpty);
    expect(entry.style, isNull);
    expect(stateOf(d), DraftState.waiting);
    expect(shown().acceptable, isTrue);
  });

  test("a draft with an HTML page is accepted only with the person's word "
      'for exactly that text; a draft cannot bring the word', () async {
    // ADR 0058, amendment 5
    const html = '<h1>Plan</h1><img src="https://pictures.example.com/a.png">';
    final before = await kept();
    final change = {
      'kind': 'artifact',
      'file': 'plan.html',
      'base': null,
      'title': 'Plan',
      'html': html,
      'reads': <String>[],
    };
    // a draft has no field for the word: one that tries is not taken
    for (final field in ['trusted', 'confirm', 'confirmed']) {
      final answer = await take(
        store,
        draftJson([
          {...change, field: true},
        ]),
      );
      expect(answer, isA<DraftRefused>(), reason: field);
    }
    final d = await taken([change]);
    await select(d);
    expect(shown().acceptable, isTrue);
    expect(SelectDrafts(store.state).pagesToTrust(d).single.file, 'plan.html');

    // no word (the dialog was cancelled, or never shown)
    await accept(d);
    expect(stateOf(d), DraftState.waiting);
    expect((await kept()).docs, before.docs);

    // a word for another text
    await store.dispatchAndWait(
      AcceptDraftAction(d, trusted: {artifactHash('$html ')}),
    );
    expect(stateOf(d), DraftState.waiting);
    expect((await kept()).docs, before.docs);

    await store.dispatchAndWait(
      AcceptDraftAction(d, trusted: {artifactHash(html)}),
    );
    expect(stateOf(d), DraftState.accepted);
    expect((await kept()).docs['plan.html'], html);
  });

  test('accepted while the builder is open: one edit, the next edit keeps '
      'it, and the builder undoes the name with it', () async {
    await store.dispatchAndWait(OpenViewEditorAction(id));
    final before = await kept();
    final d = await taken(await whole('PROPOSED'));
    await select(d);
    await accept(d);
    expect(stateOf(d), DraftState.accepted);
    expect(store.state.viewEditor.undo, hasLength(1));

    await store.dispatchAndWait(SelectViewPartAction('root'));
    await store.dispatchAndWait(EditViewDraftAction(const ViewEditAdd('Card')));
    expect((await kept()).docs[file], contains('PROPOSED'));
    expect((await kept()).docs[file], contains('card1'));
    expect((await listed()).title, 'Pumps');
    expect((await listed()).tags, ['north']);
    // somebody edited the page since: the inbox does not undo it
    expect(shown().undo, DraftUndo.changed);

    await store.dispatchAndWait(UndoViewEditAction());
    expect((await listed()).title, 'Pumps');
    await store.dispatchAndWait(UndoViewEditAction());
    expect((await kept()).docs, before.docs);
    var entry = await listed();
    expect(entry.title, 'Pump station');
    expect(entry.description, 'old');
    expect(entry.tags, isEmpty);
    expect(entry.style, isNull);

    await store.dispatchAndWait(UndoViewEditAction(redo: true));
    entry = await listed();
    expect(entry.title, 'Pumps');
    expect(entry.style, 'plant');
  });

  test('Undo in the inbox while the builder is open is one edit too', () async {
    await store.dispatchAndWait(OpenViewEditorAction(id));
    final before = await kept();
    final d = await taken(await whole('PROPOSED'));
    await select(d);
    await accept(d);
    await store.dispatchAndWait(UndoDraftAction(d));
    expect(store.state.viewEditor.docs.unlock, before.docs);
    expect((await kept()).docs, before.docs);
    expect((await listed()).title, 'Pump station');
    expect((await listed()).description, 'old');
    expect(store.state.viewEditor.undo, hasLength(2));
  });

  test('a stale base waits, says so, and Replace anyway takes it', () async {
    final base = await hashOf(file);
    await store.dispatchAndWait(OpenViewEditorAction(id));
    await store.dispatchAndWait(EditViewDraftAction(const ViewEditAdd('Card')));
    await store.dispatchAndWait(CloseViewEditorAction());

    final answer = await take(
      store,
      draftJson([pageChange('PROPOSED', base: base)]),
    ) as DraftTaken;
    expect(answer.faults.single.text, contains('older text'));
    await select(answer.id);
    expect(shown().hold, DraftHold.stale);
    await accept(answer.id);
    expect(stateOf(answer.id), DraftState.waiting);
    expect((await kept()).docs[file], isNot(contains('PROPOSED')));
    await accept(answer.id, replace: true);
    expect(stateOf(answer.id), DraftState.accepted);
    expect((await kept()).docs[file], contains('PROPOSED'));
  });

  test('two drafts to one page: the second waits once the first is '
      'accepted, also when it was on screen before', () async {
    final base = await hashOf(file);
    final one = await taken([pageChange('ONE', base: base)]);
    final two = await taken([pageChange('TWO', base: base)]);
    await select(one);
    await accept(one);
    await select(two);
    expect(shown().hold, DraftHold.stale);
    await accept(two);
    expect((await kept()).docs[file], contains('ONE'));
    await accept(two, replace: true);
    expect((await kept()).docs[file], contains('TWO'));
    // the first cannot be undone under the second
    await select(one);
    expect(shown().undo, DraftUndo.changed);
    await store.dispatchAndWait(UndoDraftAction(one));
    expect((await kept()).docs[file], contains('TWO'));
  });

  test(
    'what changed after it was shown is shown before it is accepted',
    () async {
      final d = await taken([pageChange('PROPOSED', base: await hashOf(file))]);
      await select(d);
      expect(shown().acceptable, isTrue);
      // another window writes the store: the screen does not know
      final p = await kept();
      await ViewProjects(settings).save(
        StoredProject(
          id: p.id,
          title: p.title,
          manifest: p.manifest,
          docs: {...p.docs, file: '${p.docs[file]}\n'},
        ),
        nowUs: 1,
      );
      await accept(d);
      expect(stateOf(d), DraftState.waiting);
      expect((await kept()).docs[file], isNot(contains('PROPOSED')));
      expect(shown().hold, DraftHold.stale);
    },
  );

  test('a draft with a forbidden field is refused, all faults named', () async {
    final answer = await take(
      store,
      draftJson([
        {
          'kind': 'project',
          'title': 'x',
          'writes': true,
          'artifactsInBrowser': true,
        },
        {
          ...pageChange('x'),
          'publish': true,
        },
      ]),
    );
    expect(answer, isA<DraftRefused>());
    final said = [for (final f in answer.faults) f.text].join('\n');
    expect(said, contains('writes'));
    expect(said, contains('artifactsInBrowser'));
    expect(said, contains('publish'));
    expect(store.state.drafts.inbox, isEmpty);

    // A hash of the file is no permission: the page loses it when it is
    // read (amendment 3), so no draft can bring it.
    final asked = draftOf(
      draftJson([
        {
          ...pageChange('x', base: await hashOf(file)),
          'doc': pageDoc([
            {
              'id': 'root',
              'component': 'Artifact',
              'file': 'a.html',
              'allowWrites': 'f' * 64,
            },
          ]),
        },
      ]),
    );
    final page =
        (asked as DraftReadable).draft.changes.single as PageDraftChange;
    expect(page.doc, contains('a.html'));
    expect(page.doc, isNot(contains('allowWrites')));
  });

  test('without a catalog nothing is taken', () async {
    final bare = fakeStore(settings: settings);
    final answer = await take(bare, draftJson([pageChange('x')]));
    expect(answer, isA<DraftRefused>());
  });

  test('a new project is made, stays unpublished, and Undo removes it only '
      'while nobody touched it', () async {
    final text = draftJson([
      {'kind': 'project', 'base': null, 'title': 'Boilers'},
      pageChange('hot', page: 'main', title: 'Main'),
    ], project: 'boilers');
    final d = wentIn(await take(store, text)).id;
    await select(d);
    await accept(d);
    expect((await listed('boilers')).title, 'Boilers');
    expect((await listed('boilers')).versions, isEmpty);
    expect(store.state.views.projects.map((p) => p.id), contains('boilers'));
    await store.dispatchAndWait(UndoDraftAction(d));
    expect(await ViewProjects(settings).read('boilers'), isNull);

    await accept(d);
    await store.dispatchAndWait(PublishViewProjectAction('boilers'));
    expect(shown().undo, DraftUndo.changed);
    await store.dispatchAndWait(UndoDraftAction(d));
    expect(await ViewProjects(settings).read('boilers'), isNotNull);
  });

  test(
    'declined with a word: nothing changes, the author can be told',
    () async {
      final before = (await kept()).docs;
      final d = await taken([pageChange('NO', base: await hashOf(file))]);
      await store.dispatchAndWait(DeclineDraftAction(d, said: '  too big '));
      final settled = store.state.drafts.inbox.single;
      expect(settled.state, DraftState.declined);
      expect(settled.said, 'too big');
      expect((await kept()).docs, before);
      await select(d);
      await accept(d);
      expect((await kept()).docs, before);
    },
  );

  test('at most twenty wait, counted together', () async {
    final base = await hashOf(file);
    final all = await Future.wait([
      for (var i = 0; i < 25; i++)
        take(store, draftJson([pageChange('n$i', base: base)])),
    ]);
    expect(all.whereType<DraftTaken>(), hasLength(20));
    expect({for (final a in all.whereType<DraftTaken>()) a.id}, hasLength(20));
    expect(
      all.whereType<DraftRefused>().first.faults.single.text,
      contains('full'),
    );
  });

  test('the inbox outlives a restart and a log out; an id is not given '
      'twice', () async {
    final d = await taken(await whole('PROPOSED'));
    await select(d);
    await accept(d);
    final inbox = store.state.drafts.inbox;
    for (final x in inbox) {
      expect(keptDraftOf(x.id, keptDraftText(x)), x);
    }
    final read = await Drafts(settings).read();
    expect(read.next, 2);
    expect(keptDraftOf(d, read.drafts[d]!), inbox.single);

    await store.dispatchAndWait(LogOutAction());
    expect(store.state.drafts.inbox, inbox);
    expect(store.state.drafts.selected, isNull);
    expect(await taken([pageChange('B', base: await hashOf(file))]), 'd-2');

    await Drafts(settings).write(
      next: 9,
      ids: ['d-8'],
      changed: {
        'd-8': keptDraftText(
          inbox.single.copyWith(
            id: 'd-8',
            receivedUs: DateTime.now().microsecondsSinceEpoch,
          ),
        ),
      },
    );
    final again = (await AppPersistor(settings).readState())!;
    expect(again.drafts.next, 9);
    expect(again.drafts.inbox.single.id, 'd-8');
  });

  test('the page of a draft reads live values into the inbox and nowhere '
      'else; closed, it reads nothing', () async {
    final login = FakeLogin();
    final api = login.session.api;
    final local = store = fakeStore(
      settings: settings,
      login: login,
      clock: () => DateTime.utc(2026, 12, 5, 10),
      viewCatalog: smallCatalog,
    );
    await logIn(local);
    await local.dispatchAndWait(OpenViewEditorAction(id));
    await local.dispatchAndWait(CloseViewEditorAction());
    const key = 'wy/central/downstream/m/tank/level';
    api.metas[key] = NodeMeta();
    final d = await taken([
      pageChange({'path': '/$key'}, base: await hashOf(file)),
    ]);
    final views = local.state.views;
    await select(d);
    expect(api.subs.keys, contains(key));
    api.subs[key]!.add(ValSample(key, Sample(Value.from(7), t: 1)));
    await Future<void>.delayed(const Duration(milliseconds: 400));
    expect(local.state.drafts.data.values, isNotEmpty);
    expect(local.state.views, same(views));

    local.dispatchSync(CloseDraftsAction());
    expect(api.subs[key]!.hasListener, isFalse);
    expect(local.state.drafts.data, isEmpty);
  });

  group('a flow', () {
    const root = 'wy/central';
    late FakeWyrmApi api;

    Map<String, Object?> def(int max, {int version = 3, Object? more}) => {
      'id': 'tank',
      'version': version,
      'nodes': {
        'level': {
          'type': 'subscribe',
          'key': 'wy/central/downstream/m/tank/level',
        },
        'scale': {'type': 'scale', 'input_max': max},
        'more': ?more,
      },
      'edges': [
        ['level.out', 'scale.in'],
      ],
    };

    setUp(() async {
      final login = FakeLogin();
      api = login.session.api;
      store = fakeStore(
        settings: settings,
        login: login,
        viewCatalog: smallCatalog,
      );
      await logIn(store);
      api
        ..invokes['$root/dataflows ▸ node_types'] = [
          Value.from([
            {
              'type': 'subscribe',
              'category': 'sources',
              'inputs': <String>[],
              'outputs': ['out'],
              'params': <Object>[],
            },
          ]),
        ]
        ..invokes['$root/dataflows/tank ▸ history'] = [
          Value.from([def(1)]),
        ]
        ..invokes['$root/dataflows/fresh ▸ history'] = [
          Value.from(<Object>[]),
        ]
        ..invokes['$root/dataflows ▸ validate'] = [
          Value.from({'ok': true}),
        ];
    });

    String flow(Map<String, Object?> def, {int? base, String id = 'tank'}) =>
        draftJson([
          {'kind': 'flow', 'id': id, 'base': base, 'def': def},
        ], project: null);

    test('opens in the editor as a change nobody deployed; the open of its '
        'route keeps it', () async {
      final answer = wentIn(await take(store, flow(def(7), base: 3)));
      await select(answer.id);
      expect(shown().acceptable, isTrue);
      await accept(answer.id);
      expect(stateOf(answer.id), DraftState.accepted);
      await store.dispatchAndWait(LoadFlowAction('tank', route: 'tank'));
      final fe = store.state.flowEditor;
      expect(fe.dirty, isTrue);
      expect(fe.version, 3);
      expect(fe.draft!.blocks['scale']!.cfg['input_max'], 7);
      expect(fe.deployed!.blocks['scale']!.cfg['input_max'], 1);
      expect(fe.undo.single.blocks['scale']!.cfg['input_max'], 1);
      expect(api.calls.where((c) => c.action == 'deploy'), isEmpty);
    });

    test('a new flow opens on the route of a new one, once', () async {
      final answer = await take(
        store,
        flow({...def(7), 'id': 'fresh'}, id: 'fresh'),
      ) as DraftTaken;
      await select(answer.id);
      await accept(answer.id);
      await store.dispatchAndWait(
        LoadFlowAction('', isNew: true, route: newFlowId),
      );
      expect(store.state.flowEditor.flowId, 'fresh');
      expect(store.state.flowEditor.draft!.blocks, hasLength(2));
      expect(store.state.flowEditor.dirty, isTrue);
      expect(store.state.flowEditor.deployed, isNull);
      // the next new flow is an empty one
      await store.dispatchAndWait(
        LoadFlowAction('', isNew: true, route: newFlowId),
      );
      expect(store.state.flowEditor.draft!.blocks, isEmpty);
    });

    test('waits while the editor holds a change, and when the flow has a '
        'newer version', () async {
      final answer = wentIn(await take(store, flow(def(7), base: 3)));
      await store.dispatchAndWait(LoadFlowAction('tank', route: 'tank'));
      await store.dispatchAndWait(NewFlowAction('mine'));
      await select(answer.id);
      expect(shown().hold, DraftHold.flowBusy);
      await accept(answer.id);
      expect(store.state.flowEditor.flowId, 'mine');
      expect(stateOf(answer.id), DraftState.waiting);

      store.dispatchSync(_Clean());
      expect(shown().acceptable, isTrue);
      // deployed by somebody after it was shown
      api.invokes['$root/dataflows/tank ▸ history'] = [
        Value.from([def(1), def(2, version: 4)]),
      ];
      await accept(answer.id);
      expect(stateOf(answer.id), DraftState.waiting);
      expect(shown().hold, DraftHold.stale);
    });

    test('a flow that has a newer version says so only to its own draft: '
        'another one picked meanwhile keeps what it changes', () async {
      final a = wentIn(await take(store, flow(def(7), base: 3)));
      final b = wentIn(
        await take(store, flow({...def(7), 'id': 'fresh'}, id: 'fresh')),
      );
      await select(a.id);
      api.invokes['$root/dataflows/tank ▸ history'] = [
        Value.from([def(1), def(2, version: 4)]),
      ];
      final gate = api.hold('$root/dataflows/tank ▸ history');
      final accepting = accept(a.id);
      await select(b.id);
      gate.complete();
      await accepting;
      expect(store.state.drafts.selected, b.id);
      final base = store.state.drafts.base! as DraftBaseFlow;
      expect((base.version, base.def), (0, null));
      expect(shown().acceptable, isTrue);
      // its own draft still learns of it
      await select(a.id);
      expect(shown().hold, DraftHold.stale);
    });

    test('its commands and its level are shown; what the engine does not '
        'take is refused', () async {
      final more = {
        'type': 'set',
        'path': 'wy/central/downstream/m/valve',
      };
      final answer = wentIn(
        await take(store, flow(def(1, more: more), base: 3)),
      );
      await select(answer.id);
      expect(shown().reach.uses.map((u) => (u.kind, u.key)), [
        (DraftUseKind.set, 'wy/central/downstream/m/valve'),
      ]);
      expect(shown().reach.maxperm, 'write');
      expect(shown().reach.maxpermWas, isNull);

      api.invokes['$root/dataflows ▸ validate'] = [
        Value.from({'ok': false, 'error': 'no such port'}),
      ];
      final no = await take(store, flow(def(9), base: 3));
      expect(no, isA<DraftRefused>());
      expect(no.faults.single.text, 'no such port');
      final same = await take(store, flow(def(1), base: 3));
      expect(same.faults.single.text, contains('changes nothing'));
      final other = await take(store, flow({...def(9), 'id': 'x'}, base: 3));
      expect(other, isA<DraftRefused>());
    });

    test('every field of the definition is compared: a block inside a custom '
        'block, the policy, a field Studio does not know', () {
      Map<String, Object?> whole({
        int low = 1,
        String restart = 'always',
        Object? novel,
      }) => {
        ...def(1),
        'policy': {'restart': restart},
        'novel': ?novel,
        'blocks': {
          'limit': {
            'inputs': [
              {'name': 'in', 'to': 's.in'},
            ],
            'outputs': [
              {'name': 'out', 'from': 's.out'},
            ],
            'nodes': {
              's': {'type': 'scale', 'input_min': low},
            },
            'edges': <Object>[],
          },
        },
      };
      final was = DraftBaseFlow(
        version: 3,
        def: JsonValue.of(whole()) as JsonMap,
      );
      FlowDiff diff(Map<String, Object?> now) => FlowDiff.of(
        was,
        FlowDraftChange(id: 'tank', base: 3, def: JsonValue.of(now) as JsonMap),
      );
      void expectOnly(
        FlowDiff d, {
        Set<String> blocks = const {},
        Set<String> fields = const {},
      }) {
        expect(d.nodes.changed, isEmpty);
        expect(d.nodes.added, isEmpty);
        expect(d.nodes.removed, isEmpty);
        expect(d.wires, isFalse);
        expect(d.blocks.changed, blocks);
        expect(d.fields, fields);
      }

      expectOnly(diff(whole()));
      expectOnly(diff(whole(low: 2)), blocks: {'limit'});
      expectOnly(diff(whole(restart: 'never')), fields: {'policy'});
      expectOnly(diff(whole(novel: [1])), fields: {'novel'});
      expect(diff({...whole()}..remove('blocks')).blocks.removed, {'limit'});
    });
  });
}

class _Clean extends ReduxAction<AppState> {
  @override
  AppState reduce() => state.copyWith.flowEditor(dirty: false);
}
