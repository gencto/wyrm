// The assistant asks this Studio for the person's projects and hands it
// drafts while it plans (ADR 0058, amendment 2, §3): over the real store
// and Studio's storage, with a fake agent link.
import 'dart:async';
import 'dart:convert';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/assistant/actions/ask_agent_action.dart';
import 'package:business/redux/assistant/actions/retrieve_agent_action.dart';
import 'package:business/redux/assistant/actions/set_reads_projects_action.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/drafts/actions/accept_draft_action.dart';
import 'package:business/redux/drafts/actions/decline_draft_action.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
import 'package:business/redux/links/actions/retrieve_links_action.dart';
import 'package:business/redux/session/actions/log_out_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/wyrm/decode/draft.dart';
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/draft_source.dart';
import 'package:models/draft_state.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/workspace.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/drafts.dart';
import 'support/fake_agent_link.dart';
import 'support/fake_wyrm.dart';

class _Put extends Action {
  _Put(this.change);

  final AppState Function(AppState s) change;

  @override
  AppState reduce() => change(state);
}

/// Studio's storage whose reads a test may hold.
final class _HeldStorage implements BaseKeyValueStorage {
  final _kept = InMemoryKeyValueStorage();
  Completer<void>? gate;

  /// A read waits at [gate].
  var waiting = Completer<void>();

  @override
  Future<T?> get<T>(String key) async {
    if (gate case final g?) {
      if (!waiting.isCompleted) {
        waiting.complete();
      }
      await g.future;
    }
    return _kept.get<T>(key);
  }

  @override
  Future<void> put<T>(String key, T value) => _kept.put(key, value);

  @override
  Future<void> delete(String key) => _kept.delete(key);

  @override
  Future<void> clear() => _kept.clear();
}

void main() {
  const id = 'pump-station';
  const file = 'overview.a2ui.jsonl';
  late _HeldStorage settings;
  late FakeLogin login;
  late FakeWyrmApi api;
  late Store<AppState> store;
  late FakeAgentLink link;

  Future<void> open({List<String> takes = const ['studio', 'draft']}) async {
    settings = _HeldStorage();
    login = FakeLogin();
    api = login.session.api;
    link = FakeAgentLink(api, takes: takes);
    store = fakeStore(
      settings: settings,
      login: login,
      viewCatalog: smallCatalog,
    );
    await store.dispatchAndWait(
      CreateViewProjectAction(const ViewProjectMeta(title: 'Pump station')),
    );
    await logIn(store);
    await store.dispatchAndWait(RetrieveLinksAction());
    await store.dispatchAndWait(RetrieveAgentAction());
  }

  setUp(open);

  /// What was started by a value of the broker ends.
  Future<void> rest() async {
    for (var i = 0; i < 40; i++) {
      await Future<void>.delayed(Duration.zero);
    }
    await store.waitAllActions([], completeImmediately: true);
  }

  Future<void> ask([String? parent]) async {
    await store.dispatchAndWait(
      AskAgentAction(text: 'make a page', parent: parent),
    );
  }

  /// The model calls [op], and the answer the link took; null: none came.
  Future<Map<String, Object?>?> call(
    String op, {
    Map<String, Object?>? args,
    String? body,
  }) async {
    final n = link.call(op, args: args, body: body);
    link.raise(n);
    await rest();
    return link.taken[n];
  }

  Map<Object?, Object?> result(Map<String, Object?>? answer) {
    expect(answer?['error'], isNull);
    return answer!['result']! as Map<Object?, Object?>;
  }

  Object? codeOf(Map<String, Object?>? answer) =>
      (answer?['error'] as Map<Object?, Object?>?)?['code'];

  int sent() => api.calls.where((c) => c.action == 'studio_result').length;

  Future<StoredProject> kept() async =>
      (await ViewProjects(settings).read(id))!;

  /// Puts [text] where the page of the project is kept.
  Future<void> write(String text) async {
    final p = await kept();
    await ViewProjects(settings).save(
      StoredProject(
        id: p.id,
        title: p.title,
        manifest: p.manifest,
        docs: {...p.docs, file: text},
      ),
      nowUs: 1,
    );
  }

  Map<String, Object?> studioOf(int ask) =>
      FakeAgentLink.plain(link.asks[ask]['studio']!)! as Map<String, Object?>;

  test('an ask names this Studio and what the assistant may read', () async {
    await ask();
    expect(studioOf(0), {
      'v': 1,
      'instance': matches(RegExp(r'^[0-9a-f]{32}$')),
      'catalog': 'wyrm:views/0.1',
      'read': true,
    });
    expect(link.asks[0].containsKey('draft'), isFalse);

    await store.dispatchAndWait(SetReadsProjectsAction(on: false));
    await ask();
    expect(studioOf(1)['read'], isFalse);
    expect(studioOf(1)['instance'], studioOf(0)['instance']);
  });

  test('two runs of Studio are two instances', () async {
    await ask();
    final first = studioOf(0)['instance'];
    await open();
    await ask();
    expect(studioOf(0)['instance'], isNot(first));
  });

  test('a link of before gets an ask as before', () async {
    await open(takes: const []);
    await ask();
    expect(link.asks[0].keys, isNot(contains('studio')));
    expect(link.asks[0].keys, isNot(contains('draft')));
  });

  test('the projects, with what each holds', () async {
    await ask();
    final answer = await call('projects', args: {});
    final rows = answer!['result']! as List<Object?>;
    expect(rows, hasLength(1));
    final row = rows.single! as Map<Object?, Object?>;
    expect(
      row.keys,
      unorderedEquals(['id', 'title', 'tags', 'pages', 'artifacts']),
    );
    expect(row['id'], id);
    expect(row['pages'], [
      {
        'id': 'overview',
        'title': isA<String>(),
        'bytes': utf8.encode((await kept()).docs[file]!).length,
      },
    ]);
  });

  test('two hundred projects of long names fit one answer', () async {
    for (var i = 0; i < 199; i++) {
      await store.dispatchAndWait(
        CreateViewProjectAction(
          ViewProjectMeta(title: 'Project $i ${'x' * 200}'),
        ),
      );
    }
    await ask();
    final answer = await call('projects', args: {});
    final rows = answer!['result']! as List<Object?>;
    expect(rows, hasLength(200));
    expect((rows.first! as Map).containsKey('pages'), isTrue);
    expect((rows.last! as Map)['cut'], isTrue);
  });

  test('a page is read in parts, its hash with the last one', () async {
    // characters of two and of four bytes: a part never ends inside one
    final text = 'ї🙂 ' * 15000;
    await write(text);
    await ask();
    final parts = <Map<Object?, Object?>>[];
    Object? from = 0;
    while (from != null) {
      final part = result(
        await call(
          'read',
          args: {'project': id, 'page': 'overview', 'from': from},
        ),
      );
      expect(
        utf8.encode(part['text']! as String).length,
        lessThanOrEqualTo(48000),
      );
      expect(part['base'] == null, part['next'] != null);
      parts.add(part);
      from = part['next'];
    }
    expect(parts, hasLength(3));
    expect(parts.map((p) => p['text']).join(), text);
    expect(parts.last['base'], documentHash(text));
    expect(parts.last['to'], parts.last['size']);
  });

  test(
    'the text changed while it was read, one skipped, one too big',
    () async {
      await write('a' * 100000);
      await ask();
      Map<String, Object?> at(int from) => {
        'project': id,
        'page': 'overview',
        'from': from,
      };
      expect(codeOf(await call('read', args: at(48000))), 'stale');
      result(await call('read', args: at(0)));
      expect(codeOf(await call('read', args: at(96000))), 'invalid');
      await write('b' * 100000);
      expect(codeOf(await call('read', args: at(48000))), 'stale');
      await write('c' * (256 * 1024 + 1));
      expect(codeOf(await call('read', args: at(0))), 'too_big');
      expect(
        codeOf(await call('read', args: {'project': 'none'})),
        'not_found',
      );
      expect(codeOf(await call('read', args: {'path': '/etc'})), 'invalid');
    },
  );

  test('switched off, nothing of a project leaves', () async {
    await ask();
    await store.dispatchAndWait(SetReadsProjectsAction(on: false));
    expect(codeOf(await call('projects', args: {})), 'not_allowed');
    expect(
      codeOf(await call('read', args: {'project': id, 'page': 'overview'})),
      'not_allowed',
    );
    // its faults would tell what the project holds
    final body = draftJson([pageChange('Hi', page: 'other')]);
    expect(codeOf(await call('draft', body: body)), 'not_allowed');
    expect(store.state.drafts.inbox, isEmpty);
    // something new is still taken
    final fresh = draftJson([
      {'kind': 'project', 'base': null, 'title': 'New'},
      pageChange('Hi'),
    ], project: 'new-one');
    expect(result(await call('draft', body: fresh))['ok'], isTrue);
  });

  /// Raises [n] and lets [change] come between the answer and its sending:
  /// the first try to send it fails.
  Future<void> between(int n, Future<void> Function() change) async {
    const result = '${FakeAgentLink.agent}/tasks/t-1 ▸ studio_result';
    api.errors[result] = WyrmException.of(Status.closed, 'gone');
    link.raise(n);
    for (var i = 0; i < 200 && sent() < 1; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 1));
    }
    expect(sent(), greaterThan(0));
    await change();
    // the try that was on its way when it changed is over
    final before = sent();
    for (var i = 0; i < 200 && sent() < before + 2; i++) {
      await Future<void>.delayed(const Duration(milliseconds: 1));
    }
    api.errors.remove(result);
    await rest();
  }

  Future<void> switchOff() =>
      store.dispatchAndWait(SetReadsProjectsAction(on: false));

  for (final (op, args) in [
    ('projects', <String, Object?>{}),
    ('read', <String, Object?>{'project': id, 'page': 'overview'}),
  ]) {
    test('switched off while `$op` is read: no text leaves', () async {
      await ask();
      final gate = settings.gate = Completer<void>();
      final n = link.call(op, args: args);
      link.raise(n);
      await settings.waiting.future;
      store.dispatchSync(
        _Put((s) => s.copyWith.assistant(readsProjects: false)),
      );
      settings.gate = null;
      gate.complete();
      await rest();
      expect(codeOf(link.taken[n]), 'not_allowed');
      expect(link.taken[n], isNot(contains('result')));
      expect(sent(), 1);
    });

    test('switched off before `$op` is sent: no text leaves', () async {
      await ask();
      final n = link.call(op, args: args);
      await between(n, switchOff);
      expect(codeOf(link.taken[n]), 'not_allowed');
    });
  }

  test('switched off once a draft was taken: no faults leave', () async {
    await ask();
    final n = link.call(
      'draft',
      body: draftJson([pageChange('Hi', base: '0' * 64)]),
    );
    await between(n, switchOff);
    // it was taken with a warning about the text it was made from
    final draft = store.state.drafts.inbox.single;
    expect(draft.faults, isNotEmpty);
    expect(link.taken[n]!['result'], {
      'ok': true,
      'id': draft.id,
      'faults': <Object?>[],
    });
  });

  test('the switch is kept, and outlives a log out', () async {
    await store.dispatchAndWait(SetReadsProjectsAction(on: false));
    await store.dispatchAndWait(LogOutAction());
    expect(store.state.assistant.readsProjects, isFalse);
    expect(await settings.get<bool>(SetReadsProjectsAction.key), isFalse);
  });

  test('a draft is taken, accepted, and the next ask says so', () async {
    await ask();
    final body = draftJson([
      pageChange(
        'Насос' * 12000,
        base: documentHash((await kept()).docs[file]!),
      ),
    ]);
    final answer = result(await call('draft', body: body));
    expect(answer['ok'], isTrue);
    final draft = store.state.drafts.inbox.single;
    expect(answer['id'], draft.id);
    expect(
      draft.source,
      const DraftSource.chat(link: FakeAgentLink.agent, task: 't-1'),
    );
    expect(draft.state, DraftState.waiting);
    expect((await kept()).docs[file], isNot(contains('Насос')));

    // still waiting: there is nothing to say
    await ask('t-1');
    expect(link.asks[1].containsKey('draft'), isFalse);

    await store.dispatchAndWait(SelectDraftAction(draft.id));
    await store.dispatchAndWait(AcceptDraftAction(draft.id));
    expect((await kept()).docs[file], contains('Насос'));
    // the task between is of the same talk
    await ask('t-2');
    expect(FakeAgentLink.plain(link.asks[2]['draft']!), {
      'id': draft.id,
      'accepted': true,
    });
    // once is enough
    await ask('t-3');
    expect(link.asks[3].containsKey('draft'), isFalse);
  });

  test('a declined draft goes with the word for the author', () async {
    await ask();
    final body = draftJson([
      pageChange('Hi', base: documentHash((await kept()).docs[file]!)),
    ]);
    await call('draft', body: body);
    final draft = store.state.drafts.inbox.single;
    await store.dispatchAndWait(SelectDraftAction(draft.id));
    await store.dispatchAndWait(
      DeclineDraftAction(draft.id, said: 'too large'),
    );
    // a new talk is not told of it
    await ask();
    expect(link.asks[1].containsKey('draft'), isFalse);
    // an ask that did not go through told nobody
    final asks = api.answers.remove('${FakeAgentLink.agent} ▸ ask')!;
    await ask('t-1');
    api.answers['${FakeAgentLink.agent} ▸ ask'] = asks;
    await ask('t-1');
    expect(FakeAgentLink.plain(link.asks.last['draft']!), {
      'id': draft.id,
      'accepted': false,
      'said': 'too large',
    });
  });

  test('a refused draft is answered with its faults', () async {
    await ask();
    final body = draftJson([
      pageChange('Hi', base: '0' * 64),
      for (var i = 0; i < 12; i++)
        {
          ...pageChange('Hi', page: 'p$i'),
          'doc': pageDoc([
            {
              'id': 'root',
              'component': 'Column',
              'children': ['a', 'b', 'c', 'd'],
            },
          ]),
        },
    ]);
    final answer = result(await call('draft', body: body));
    expect(answer['ok'], isFalse);
    expect(answer.containsKey('id'), isFalse);
    final faults = answer['faults']! as List<Object?>;
    expect(faults, hasLength(40));
    expect((faults.first! as Map)['level'], 'bad');
    expect(answer['more'], greaterThan(0));
    expect(store.state.drafts.inbox, isEmpty);
    final card = store.state.tasks.refusedDrafts['t-1']!;
    expect(card.title, 'Bigger numbers');
    expect(card.faults.length, 40 + (answer['more']! as int));

    expect(codeOf(await call('draft', body: 'no json')), isNull);
    expect(store.state.tasks.refusedDrafts['t-1']!.title, isNull);
    // the next one is right: the card of the refused one goes
    await call(
      'draft',
      body: draftJson([
        pageChange('Hi', base: documentHash((await kept()).docs[file]!)),
      ]),
    );
    expect(store.state.tasks.refusedDrafts, isEmpty);
  });

  test('a call seen twice is answered once', () async {
    await ask();
    final body = draftJson([
      pageChange('Hi', base: documentHash((await kept()).docs[file]!)),
    ]);
    final n = link.call('draft', body: body);
    link
      ..raise(n)
      ..raise(n);
    await rest();
    // a reconnect gives the value again
    link.raise(n);
    await rest();
    expect(sent(), 1);
    expect(link.refused, 0);
    expect(store.state.drafts.inbox, hasLength(1));
  });

  test(
    'the answer is lost on its way: sent again, the draft taken once',
    () async {
      await ask();
      const result = '${FakeAgentLink.agent}/tasks/t-1 ▸ studio_result';
      api.errors[result] = WyrmException.of(Status.closed, 'gone');
      final n = link.call(
        'draft',
        body: draftJson([
          pageChange('Hi', base: documentHash((await kept()).docs[file]!)),
        ]),
      );
      link.raise(n);
      for (var i = 0; i < 60 && sent() < 3; i++) {
        await Future<void>.delayed(const Duration(milliseconds: 1));
      }
      link.raise(n);
      api.errors.remove(result);
      await rest();
      expect(link.taken[n]!['result'], containsPair('ok', true));
      expect(store.state.drafts.inbox, hasLength(1));
    },
  );

  test('the broker is away while the call is read: taken up again', () async {
    await ask();
    const record = '${FakeAgentLink.agent}/tasks/t-1 ~state';
    api.errors[record] = WyrmException.of(Status.closed, 'gone');
    final n = link.call('projects', args: {});
    link.raise(n);
    await rest();
    expect(sent(), 0);
    api.errors.remove(record);
    link.raise(n);
    await rest();
    expect(link.taken[n], contains('result'));
    expect(sent(), 1);
  });

  test("another Studio's task is left alone", () async {
    // the same person asked for it in another run of Studio
    api.docs['${FakeAgentLink.agent}/tasks/t-9 ~state'] = Value.from({});
    link.value({'studio': 1}, task: 't-9');
    await rest();
    expect(sent(), 0);
    expect(
      api.calls.where((c) => c.action == 'studio_args'),
      isEmpty,
    );
  });

  test('a call heard before the ask is answered', () async {
    late int n;
    link.early = (_) {
      n = link.call('projects', args: {});
      link.raise(n);
    };
    await ask();
    await rest();
    expect(link.taken[n], contains('result'));
    expect(sent(), 1);
  });

  test('a locked Studio is closed', () async {
    await ask();
    store.dispatchSync(_Put((s) => s.copyWith.device(locked: true)));
    for (final (op, args, body) in [
      ('projects', <String, Object?>{}, null),
      ('read', <String, Object?>{'project': id}, null),
      ('open', <String, Object?>{'workspace': 'views'}, null),
      ('draft', null, draftJson([pageChange('Hi')])),
    ]) {
      expect(codeOf(await call(op, args: args, body: body)), 'closed');
    }
    expect(store.state.drafts.inbox, isEmpty);
    expect(store.state.tasks.offers, isEmpty);
  });

  test('locked while the answer waits to be sent: no text leaves', () async {
    await ask();
    final n = link.call('read', args: {'project': id});
    await between(n, () async {
      store.dispatchSync(_Put((s) => s.copyWith.device(locked: true)));
    });
    expect(codeOf(link.taken[n]), 'closed');
  });

  test(
    'another site on screen before `read` is sent: no text leaves',
    () async {
      await ask();
      final n = link.call('read', args: {'project': id});
      await between(n, () async {
        store.dispatchSync(
          _Put(
            (s) => s.copyWith.assistant(agent: 'wy/north/downstream/agent'),
          ),
        );
      });
      expect(codeOf(link.taken[n]), 'closed');
    },
  );

  /// Raises [n] and lets [change] come while Studio's store is read for it.
  Future<void> whileRead(int n, AppState Function(AppState) change) async {
    final gate = settings.gate = Completer<void>();
    link.raise(n);
    await settings.waiting.future;
    store.dispatchSync(_Put(change));
    settings.gate = null;
    gate.complete();
    await rest();
  }

  for (final (what, code, change)
      in <(String, String, AppState Function(AppState))>[
        (
          'another site is opened',
          'closed',
          (s) => s.copyWith.assistant(agent: 'wy/north/downstream/agent'),
        ),
        ('Studio is locked', 'closed', (s) => s.copyWith.device(locked: true)),
        (
          'the reading goes off',
          'not_allowed',
          (s) => s.copyWith.assistant(readsProjects: false),
        ),
      ]) {
    test('$what while a draft is looked at: it is not taken', () async {
      await ask();
      final n = link.call(
        'draft',
        body: draftJson([pageChange('Hi', base: '0' * 64)]),
      );
      await whileRead(n, change);
      expect(codeOf(link.taken[n]), code);
      expect(store.state.drafts.inbox, isEmpty);
      expect(store.state.tasks.refusedDrafts, isEmpty);
    });
  }

  test('another site is opened while a place is looked up: no button, and '
      'none is said to be there', () async {
    await ask();
    final n = link.call('open', args: {'project': id});
    await whileRead(
      n,
      (s) => s.copyWith.assistant(agent: 'wy/north/downstream/agent'),
    );
    expect(codeOf(link.taken[n]), 'closed');
    expect(store.state.tasks.offers, isEmpty);
  });

  test('signed out, nothing is sent', () async {
    await ask();
    final n = link.call('projects', args: {});
    await store.dispatchAndWait(LogOutAction());
    link.raise(n);
    await rest();
    expect(sent(), 0);
  });

  test('a place is offered, never opened', () async {
    await ask();
    expect(result(await call('open', args: {'project': id})), {'ok': true});
    result(await call('open', args: {'project': id}));
    result(await call('open', args: {'workspace': 'history'}));
    expect(store.state.tasks.offers['t-1'], [
      const ProjectPlace(id),
      const WorkspacePlace(Workspace.history),
    ]);
    expect(
      codeOf(await call('open', args: {'node': 'wy/other/downstream/x'})),
      'not_allowed',
    );
    expect(
      codeOf(await call('open', args: {'project': 'none'})),
      'not_found',
    );
    expect(
      codeOf(await call('open', args: {'project': id, 'flow': 'a'})),
      'invalid',
    );
  });

  test('a call of a newer link is refused', () async {
    await ask();
    expect(codeOf(await call('publish', args: {})), 'invalid');
  });
}
