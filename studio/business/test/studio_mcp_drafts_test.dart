// The draft tools of Studio's MCP server (ADR 0079, ADR 0058 part H): what a
// client proposes waits in the inbox, by the inbox's own check, and only its
// author hears of it again.
import 'dart:convert';
import 'dart:io';

import 'package:business/persistor.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/accept_draft_action.dart';
import 'package:business/redux/drafts/actions/decline_draft_action.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
import 'package:business/redux/drafts/actions/undo_draft_action.dart';
import 'package:business/redux/studio_mcp/actions/add_mcp_client_action.dart';
import 'package:business/redux/studio_mcp/actions/remove_mcp_client_action.dart';
import 'package:business/redux/studio_mcp/actions/set_mcp_client_sees_action.dart';
import 'package:business/wyrm/decode/draft.dart' show documentHash;
import 'package:business/wyrm/decode/view_doc.dart' show ViewBindings;
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:business/wyrm/mcp/studio_mcp.dart';
import 'package:business/wyrm/mcp/tools/studio_tools.dart';
import 'package:business/wyrm/session.dart' show parseGateways;
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft_state.dart';

import 'package:models/grant.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart' show NodeMeta, Perm, Value;

import 'support/drafts.dart';
import 'support/fake_wyrm.dart';
import 'support/mcp_desk.dart';

const _manifest =
    '{"wyrm_views":1,"id":"boilers","title":"Boilers","home":"main",'
    '"pages":[{"id":"main","title":"Main","doc":"main.a2ui.jsonl"}],'
    '"nav":[{"page":"main"}]}';

const _temp = 'wy/plant/downstream/modbus/boiler/temp';

void main() {
  late McpDesk desk;
  late FakeSession session;
  late InMemoryKeyValueStorage settings;
  final example = File(
    '../../contracts/studio/example.a2ui.jsonl',
  ).readAsStringSync();
  final base = documentHash(example);

  AppState initial() => AppState.initial().copyWith.site(
    name: 'plant',
    connected: true,
    max: Perm.config,
    grants: const IListConst([
      Grant(key: 'wy/plant/downstream/**', level: Perm.read),
    ]),
  );

  setUp(() async {
    session = FakeSession(
      who: identityOf(
        subject: 'user:olena',
        site: 'plant',
        roles: const ['viewer'],
        max: 'config',
        grants: const [('wy/plant/downstream/**', 'read')],
      ),
    );
    session.api.metas[_temp] = NodeMeta();
    settings = InMemoryKeyValueStorage();
    desk = await McpDesk.open(
      initial: initial(),
      session: session,
      kept: settings,
    );
    await depsOf(desk.store).viewProjects.save(
      StoredProject(
        id: 'boilers',
        title: 'Boilers',
        manifest: 'project.json',
        docs: const {'project.json': _manifest}.lock
            .add('main.a2ui.jsonl', example)
            .unlock,
      ),
      nowUs: 1,
    );
  });
  tearDown(() => desk.close());

  Map<String, Object?> draft(
    List<Map<String, Object?>> changes, {
    String? project = 'boilers',
  }) => {'title': 'A page', 'project': ?project, 'changes': changes};

  /// A change of the page `main`: the value at [key].
  Map<String, Object?> value(String key, {String? from}) => {
    'kind': 'page',
    'page': 'main',
    'base': from ?? base,
    'title': 'Main',
    'doc': pageDoc([
      {
        'id': 'root',
        'component': 'Value',
        'label': 'Now',
        'value': {'path': '/$key'},
      },
    ]),
  };

  Map<String, Object?> html(
    String text, {
    List<String> reads = const [],
    List<String> writes = const [],
  }) => {
    'kind': 'artifact',
    'file': 'a.html',
    'base': null,
    'title': 'A',
    'html': text,
    'reads': reads,
    'writes': writes,
  };

  List<Map<String, Object?>> bad(Map<String, Object?> answer) => [
    for (final f in (answer['faults']! as List).cast<Map<String, Object?>>())
      if (f['level'] == 'bad') f,
  ];

  Future<String> proposed(Map<String, Object?> d, {String? bearer}) async {
    final r = await desk.call('studio_draft', d, bearer);
    expect(r['ok'], isTrue, reason: '$r');
    return r['id']! as String;
  }

  Future<List<Map<String, Object?>>> status([
    String? id,
    String? bearer,
  ]) async {
    final r = await desk.call('studio_draft_status', {'id': ?id}, bearer);
    return (r['drafts']! as List).cast<Map<String, Object?>>();
  }

  Future<void> accept(String id) async {
    await desk.store.dispatchAndWait(SelectDraftAction(id));
    await desk.store.dispatchAndWait(AcceptDraftAction(id));
  }

  Future<String> kept() async => (await depsOf(
    desk.store,
  ).viewProjects.read('boilers'))!.docs['main.a2ui.jsonl']!;

  test('the hints say what each tool does', () {
    final tools = {for (final t in studioTools()) t.id: t};
    final put = tools[McpToolId.draft]!;
    expect(
      (put.readOnly, put.destructive, put.idempotent),
      (
        false,
        false,
        false,
      ),
    );
    expect(tools[McpToolId.draftCheck]!.readOnly, isTrue);
    expect(tools[McpToolId.draftStatus]!.readOnly, isTrue);
    for (final id in McpToolId.values) {
      expect(tools, contains(id));
    }
  });

  group('checking', () {
    Future<Map<String, Object?>> check(Map<String, Object?> d) =>
        desk.call('studio_draft_check', d);

    test('its shape, each fault with its place', () async {
      final r = await check(
        draft([
          {'kind': 'page', 'page': 'main'},
        ]),
      );
      expect(r['ok'], isFalse);
      expect([for (final f in bad(r)) f['at']], contains('changes[0].base'));
      expect(r['changes'], isEmpty);
    });

    test('a good one: what it would change, and nothing is kept', () async {
      final r = await check(draft([value(_temp)]));
      expect(r['ok'], isTrue, reason: '$r');
      expect(r['faults'], isEmpty);
      expect((r['changes']! as List).single, {
        'kind': 'page',
        'page': 'main',
        'new': false,
        'lines_added': 2,
        'lines_removed': 2,
      });
      expect(desk.store.state.drafts.inbox, isEmpty);
      expect(await kept(), example);
    });

    test('a text read before it changed is said, as the inbox says it, and '
        'no answer gives the hash of the new one', () async {
      final r = await check(draft([value(_temp, from: '0' * 64)]));
      expect(r['ok'], isTrue);
      final fault = (r['faults']! as List).single as Map;
      expect(fault['level'], 'warn');
      expect(fault['text'], contains('older text'));
      expect(jsonEncode(r), isNot(contains(base)));
    });

    test('a key that is not in the tree, one the person may not read, a '
        'part that is not of the catalog', () async {
      const gone = 'wy/plant/downstream/modbus/boiler/tmep';
      final missing = await check(draft([value(gone)]));
      expect(missing['ok'], isFalse);
      final fault = bad(missing).single;
      expect(fault['key'], gone);
      expect(fault['text'], contains('does not exist'));

      session.api.metas['wy/plant/sys/version'] = NodeMeta();
      final hidden = await check(draft([value('wy/plant/sys/version')]));
      expect(
        [for (final f in hidden['faults']! as List) (f as Map)['key']],
        contains('wy/plant/sys/version'),
      );

      final change = value(_temp);
      change['doc'] = pageDoc([
        {'id': 'root', 'component': 'Marquee'},
      ]);
      final strange = await check(draft([change]));
      expect(jsonEncode(strange['faults']), contains('not in the catalog'));
    });

    test('what an HTML page is not taken for', () async {
      final r = await check(
        draft([
          html('<iframe></iframe>', reads: ['wy/plant/downstream/a/~meta']),
        ]),
      );
      expect(bad(r), hasLength(greaterThanOrEqualTo(2)));
    });

    test('no draft gives what only a person switches on', () async {
      final r = await check(
        draft([
          {...html('<p>'), 'allowWrites': '00'},
          {'kind': 'project', 'base': null, 'artifactsInBrowser': true},
        ]),
      );
      expect(
        [for (final f in bad(r)) '${f['at']}'],
        [contains('allowWrites'), contains('artifactsInBrowser')],
      );
    });

    test('the same faults as the draft itself; forty of them, and how many '
        'more', () async {
      final many = draft([
        {
          ...value(_temp),
          'doc': pageDoc([
            {
              'id': 'root',
              'component': 'Column',
              'children': [for (var i = 0; i < 50; i++) 'v$i'],
            },
            for (var i = 0; i < 50; i++)
              {
                'id': 'v$i',
                'component': 'Value',
                'value': {'path': '/wy/plant/downstream/none/p$i'},
              },
          ]),
        },
      ]);
      final asked = await check(many);
      final sent = await desk.call('studio_draft', many);
      expect(asked['faults'], hasLength(40));
      expect(asked['more_faults'], greaterThanOrEqualTo(10));
      expect(sent['ok'], isFalse);
      expect(sent, isNot(contains('id')));
      expect(sent['faults'], asked['faults']);
      expect(sent['more_faults'], asked['more_faults']);
      expect(desk.store.state.drafts.inbox, isEmpty);
    });
  });

  test('proposed, it waits with the name of its client; accepted, the page '
      'is in the project; taken back, it waits again', () async {
    final id = await proposed(draft([value(_temp)]));
    final d = desk.store.state.drafts.inbox.single;
    expect(d.source, isNot(chatSource));
    expect(jsonEncode(await status(id)), contains('"waiting"'));
    expect(await kept(), example);

    await accept(id);
    expect(await status(id), [
      {
        'id': id,
        'title': 'A page',
        'project': 'boilers',
        'state': 'accepted',
      },
    ]);
    expect(await kept(), contains('"Now"'));
    await desk.store.dispatchAndWait(UndoDraftAction(id));
    expect((await status(id)).single['state'], 'waiting');
  });

  test("declined, with the person's word", () async {
    final one = await proposed(draft([value(_temp)]));
    final two = await proposed(draft([html('<p>x</p>')]));
    await desk.store.dispatchAndWait(
      DeclineDraftAction(one, said: 'Use bar, not °C'),
    );
    final all = await status();
    expect([for (final d in all) d['id']], [two, one]);
    expect(all.last['state'], 'declined');
    expect(all.last['said'], 'Use bar, not °C');
    expect(all.first, isNot(contains('said')));
  });

  test("one client neither hears of another's draft nor acts on it, with "
      'the same name too, also after a restart', () async {
    final add = AddMcpClientAction('laptop');
    await desk.store.dispatchAndWait(add);
    final other = add.token!;
    for (final c in desk.store.state.studioMcp.clients) {
      await desk.store.dispatchAndWait(SetMcpClientSeesAction(c.id, on: true));
    }
    final id = await proposed(draft([value(_temp)]));
    expect(await status(null, other), isEmpty);
    for (final (tool, args) in [
      ('studio_draft_status', {'id': id}),
      ('studio_screenshot', {'draft': id}),
      ('studio_open', {'draft': id}),
    ]) {
      final r = await desk.call(tool, args, other);
      final none = await desk.call(tool, {
        for (final k in args.keys) k: 'd-999',
      }, other);
      expect((r['error']! as Map)['code'], 'not_found', reason: tool);
      expect(r, none, reason: 'it does not say that there is one');
    }
    expect(desk.host.pictures, 0);
    expect(desk.host.opened, isEmpty);

    // what the chat proposed is no client's
    await take(desk.store, jsonEncode(draft([html('<p>')])));
    expect(await status(), hasLength(1));

    // whose it is outlives the program
    final again = (await AppPersistor(settings).readState())!;
    expect(again.drafts.inbox.last, desk.store.state.drafts.inbox.last);
  });

  test('a client removed, or Studio locked, while the draft is checked '
      'leaves none behind', () async {
    final api = session.api..metaDelay = const Duration(milliseconds: 400);
    Future<void> during(Future<void> Function() what) async {
      final asked = desk.call('studio_draft', draft([value(_temp)]));
      while (api.metaInFlight == 0) {
        await Future<void>.delayed(const Duration(milliseconds: 5));
      }
      await what();
      expect(await asked, contains('error'));
      expect(desk.store.state.drafts.inbox, isEmpty);
    }

    await during(
      () async => desk.put((s) => s.copyWith.device(locked: true)),
    );
    desk.put((s) => s.copyWith.device(locked: false));
    final id = desk.store.state.studioMcp.clients.single.id;
    await during(
      () => desk.store.dispatchAndWait(RemoveMcpClientAction(id)),
    );
  });

  test('locked or logged out, no draft tool answers', () async {
    desk.put((s) => s.copyWith.device(locked: true));
    for (final (tool, args) in [
      ('studio_draft', draft([value(_temp)])),
      ('studio_draft_check', draft([value(_temp)])),
      ('studio_draft_status', const <String, Object?>{}),
    ]) {
      expect(await desk.refusal(tool, args), 'locked', reason: tool);
    }
  });

  test('a full inbox takes no more', () async {
    for (var i = 0; i < 20; i++) {
      await proposed(draft([value(_temp)]));
    }
    final r = await desk.call('studio_draft', draft([value(_temp)]));
    expect(r['ok'], isFalse);
    expect(bad(r).single['text'], contains('full'));
  });

  group('a picture of a draft', () {
    Future<String?> no(Map<String, Object?> args) =>
        desk.refusal('studio_screenshot', args);
    Future<void> see() => desk.store.dispatchAndWait(
      SetMcpClientSeesAction(
        desk.store.state.studioMcp.clients.single.id,
        on: true,
      ),
    );
    Future<McpReply> draw(Map<String, Object?> args) => desk.ask(
      'tools/call',
      params: {'name': 'studio_screenshot', 'arguments': args},
      name: 'studio_screenshot',
    );

    test('behind the same switch', () async {
      final id = await proposed(draft([value(_temp)]));
      expect(await no({'draft': id}), 'not_allowed');
      expect(desk.host.pictures, 0);
    });

    test('its page as proposed, with nothing loaded', () async {
      await see();
      final id = await proposed(draft([value(_temp)]));
      await draw({'draft': id});
      final (texts, page, only) = desk.host.drawn!;
      expect(page, 'main');
      // the kept page reads it already; what the draft adds is no part of it
      ViewBindings reads(String key) =>
          only!.shown(ViewBindings(keys: {key})).bindings;
      expect(reads(_temp).keys, {_temp});
      expect(reads('wy/plant/downstream/modbus/boiler/sp2').keys, isEmpty);
      expect(texts.docs['main.a2ui.jsonl'], contains('"Now"'));
      expect(await kept(), example);
    });

    test('of an HTML page: the page it was given', () async {
      await see();
      final id = await proposed(draft([html('<p>x</p>')]));
      await draw({'draft': id});
      expect(desk.host.drawn!.$2, 'a');
      await draw({'draft': id, 'page': 'main'});
      expect(desk.host.drawn!.$2, 'main');
      expect(desk.host.drawn!.$3, isNotNull);
    });

    test('not together with a project, not once it is answered', () async {
      await see();
      final id = await proposed(draft([value(_temp)]));
      expect(await no({'draft': id, 'project': 'boilers'}), 'invalid');
      expect(await no({'draft': 'boilers'}), 'invalid');
      await accept(id);
      expect(desk.store.state.drafts.inbox.single.state, DraftState.accepted);
      expect(await no({'draft': id}), 'not_found');
      expect(desk.host.pictures, 0);
    });
  });

  test('its own draft is shown in the inbox', () async {
    final id = await proposed(draft([value(_temp)]));
    expect(await desk.refusal('studio_open', {'draft': id}), isNull);
    expect((desk.host.opened.single as InboxPlace).id, id);
  });

  test('while the person looks at one draft, no client changes what the '
      'inbox shows', () async {
    final one = await proposed(draft([value(_temp)]));
    final two = await proposed(draft([html('<p>x</p>')]));
    await desk.store.dispatchAndWait(SelectDraftAction(one));
    desk.host.screen = StudioScreen.drafts;
    for (final (tool, args) in [
      ('studio_open', {'draft': two}),
      ('studio_open', {'workspace': 'views'}),
      ('studio_open', {'project': 'boilers'}),
      ('studio_settings_set', {'name': 'language', 'value': 'uk'}),
      ('studio_settings_set', {'name': 'theme', 'value': 'dark'}),
    ]) {
      expect(await desk.refusal(tool, args), 'busy', reason: '$args');
    }
    expect(desk.host.opened, isEmpty);
    expect(desk.store.state.drafts.selected, one);
    expect(desk.store.state.drafts.guard, isNull);
    // the same one again, and a new one that only waits
    expect(await desk.refusal('studio_open', {'draft': one}), isNull);
    await proposed(draft([value(_temp)]));
    expect(desk.store.state.drafts.selected, one);
    // its row may have moved the buttons: a press now does nothing
    expect(desk.store.state.drafts.guard, isNotNull);
    await desk.store.dispatchAndWait(AcceptDraftAction(one));
    expect((await status(one)).single['state'], 'waiting');
    // off that page the client may show things again
    desk.host.screen = StudioScreen.workspace;
    expect(await desk.refusal('studio_open', {'draft': two}), isNull);
  });

  test('a flow: checked by the engine, accepted into the editor, not '
      'deployed; it has no page', () async {
    desk.put(
      (s) => s.copyWith.site(
        gateway: parseGateways('http://127.0.0.1:1').single,
      ),
    );
    const flows = 'wy/plant/dataflows';
    final def = {
      'id': 'f',
      'version': 1,
      'nodes': {
        'level': {'type': 'subscribe', 'key': _temp},
      },
      'edges': <Object>[],
    };
    final d = draft([
      {'kind': 'flow', 'id': 'f', 'base': null, 'def': def},
    ], project: null);
    session.api.invokes['$flows ▸ node_types'] = [
      Value.from([
        {
          'type': 'subscribe',
          'category': 'sources',
          'inputs': <String>[],
          'outputs': ['out'],
          'params': <Object>[],
        },
      ]),
    ];
    session.api.invokes['$flows/f ▸ history'] = [Value.from(<Object>[])];
    session.api.invokes['$flows ▸ validate'] = [
      Value.from({'ok': false, 'error': 'nodes.level: no'}),
    ];
    final refused = await desk.call('studio_draft', d);
    expect(refused['ok'], isFalse);
    expect(jsonEncode(bad(refused)), contains('nodes.level: no'));

    session.api.invokes['$flows ▸ validate'] = [
      Value.from({'ok': true}),
    ];
    final asked = await desk.call('studio_draft_check', d);
    expect(asked['changes'], [
      {'kind': 'flow', 'id': 'f', 'new': true},
    ]);
    final id = await proposed(d);
    await accept(id);
    expect(await status(id), [
      {
        'id': id,
        'title': 'A page',
        'flow': 'f',
        'state': 'accepted',
        'opened_in_editor': true,
      },
    ]);
    expect(session.api.calls.where((c) => c.action == 'deploy'), isEmpty);
    await desk.store.dispatchAndWait(
      SetMcpClientSeesAction(
        desk.store.state.studioMcp.clients.single.id,
        on: true,
      ),
    );
    expect(await desk.refusal('studio_screenshot', {'draft': id}), 'invalid');
  });

  test('the largest draft fits a request of the server', () {
    expect(StudioMcp.maxBody, greaterThan(maxDraft));
  });
}

/// 2 MiB, as the contract says.
const int maxDraft = 2 * 1024 * 1024;
