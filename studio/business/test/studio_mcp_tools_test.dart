// The tools of Studio's MCP server (ADR 0079): what they answer and what
// they refuse, over the server as a client meets it.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:business/redux/app_state.dart';
import 'package:business/redux/problems/actions/dismiss_toast_action.dart';
import 'package:business/redux/studio_mcp/actions/remove_mcp_client_action.dart';
import 'package:business/redux/studio_mcp/actions/set_mcp_client_sees_action.dart';
import 'package:business/redux/studio_mcp/actions/undo_studio_setting_action.dart';
import 'package:business/wyrm/decode/draft.dart' show documentHash;
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/flow_draft.dart';
import 'package:models/grant.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/panel_slot.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm, Value;

import 'support/fake_wyrm.dart';
import 'support/mcp_desk.dart';

const _manifest =
    '{"wyrm_views":1,"id":"boilers","title":"Boilers","home":"main",'
    '"pages":[{"id":"main","title":"Main","doc":"main.a2ui.jsonl"},'
    '{"id":"long","title":"Long","doc":"long.a2ui.jsonl"}],'
    '"nav":[{"page":"main"}]}';

void main() {
  late McpDesk desk;
  final example = File(
    '../../contracts/studio/example.a2ui.jsonl',
  ).readAsStringSync();
  // two-byte characters: a part of 48 000 bytes must not cut one
  final long = 'a${'ї' * 60000}';

  Future<void> keep(Map<String, String> docs) async {
    await depsOf(desk.store).viewProjects.save(
      StoredProject(
        id: 'boilers',
        title: 'Boilers',
        manifest: 'project.json',
        docs: docs,
      ),
      nowUs: 1,
    );
  }

  setUp(() async {
    desk = await McpDesk.open(
      initial: AppState.initial().copyWith.site(
        name: 'plant',
        connected: true,
        max: Perm.config,
        grants: const IListConst([
          Grant(key: 'wy/plant/downstream/**', level: Perm.read),
        ]),
      ),
    );
    await keep({
      'project.json': _manifest,
      'main.a2ui.jsonl': example,
      'long.a2ui.jsonl': long,
    });
  });
  tearDown(() => desk.close());

  test('status: the site and the screen of a Studio in use', () async {
    final s = await desk.call('studio_status');
    expect(s['site'], 'plant');
    expect(s['screen'], 'workspace');
    expect(s['workspace'], 'views');
    expect(s['can'], {'see_pages': false});
  });

  test('catalog: the rules, a part, the example, and no other name', () async {
    final all = await desk.call('studio_catalog');
    final parts = (all['parts']! as List).cast<String>();
    expect(all['rules'], contains('- `${parts.first}`:'));
    final part = await desk.call('studio_catalog', {'part': parts.first});
    expect(part['schema'], isA<Map<String, Object?>>());
    final text = await desk.call('studio_catalog', {'part': 'example'});
    expect(text['text'], example);
    expect(await desk.refusal('studio_catalog', {'part': 'x'}), 'not_found');
    expect(await desk.refusal('studio_catalog', {'prat': 'x'}), 'invalid');
  });

  test('projects: ids, pages and sizes', () async {
    final all = (await desk.call('studio_projects'))['projects']! as List;
    final p = all.single as Map<String, Object?>;
    expect(p['id'], 'boilers');
    expect(p['pages'], [
      {'id': 'main', 'title': 'Main', 'bytes': utf8.encode(example).length},
      {'id': 'long', 'title': 'Long', 'bytes': 120001},
    ]);
  });

  group('reading a document', () {
    Map<String, Object?> at(int from) => {
      'project': 'boilers',
      'page': 'long',
      'from': from,
    };

    test('in parts that end at a character; the hash with the last', () async {
      final out = StringBuffer();
      var from = 0;
      final sizes = <int>[];
      while (true) {
        final part = await desk.call('studio_project_read', at(from));
        out.write(part['text']);
        sizes.add((part['to']! as int) - from);
        if (part['next'] case final int next) {
          expect(part, isNot(contains('base')));
          from = next;
        } else {
          expect(part['base'], documentHash(long));
          break;
        }
      }
      expect(out.toString(), long);
      expect(sizes, [47999, 48000, 24002]);
    });

    test('nobody skips to the hash', () async {
      expect(
        await desk.refusal('studio_project_read', at(95999)),
        'stale',
      );
      await desk.call('studio_project_read', at(0));
      expect(
        await desk.refusal('studio_project_read', at(95999)),
        'invalid',
      );
      // the reading goes on where it was
      final second = await desk.call('studio_project_read', at(47999));
      expect(second['next'], 95999);
    });

    test('a text that changed between two parts is stale', () async {
      await desk.call('studio_project_read', at(0));
      await keep({
        'project.json': _manifest,
        'main.a2ui.jsonl': example,
        'long.a2ui.jsonl': 'b$long',
      });
      expect(await desk.refusal('studio_project_read', at(47999)), 'stale');
    });

    test('open in the builder: the texts there', () async {
      desk.put(
        (s) => s.copyWith.viewEditor(
          project: 'boilers',
          manifest: 'project.json',
          docs: {
            'project.json': _manifest,
            'main.a2ui.jsonl': 'edited',
          }.lock,
        ),
      );
      final r = await desk.call('studio_project_read', {
        'project': 'boilers',
        'page': 'main',
      });
      expect(r['text'], 'edited');
      expect(r['base'], documentHash('edited'));
    });

    test('the manifest; what is not there; both names', () async {
      final m = await desk.call('studio_project_read', {'project': 'boilers'});
      expect(m['text'], _manifest);
      Future<String?> no(Map<String, Object?> args) =>
          desk.refusal('studio_project_read', args);
      expect(await no({'project': 'x'}), 'not_found');
      expect(await no({'project': 'boilers', 'page': 'x'}), 'not_found');
      expect(await no({'project': 'boilers', 'file': 'x.html'}), 'not_found');
      expect(await no({'project': '../x'}), 'invalid');
      expect(await no({}), 'invalid');
      expect(
        await no({'project': 'boilers', 'page': 'main', 'file': 'x.html'}),
        'invalid',
      );
    });
  });

  group('open', () {
    Future<String?> no(Map<String, Object?> args) =>
        desk.refusal('studio_open', args);

    test('a workspace, a node, a page, a flow', () async {
      for (final args in [
        {'workspace': 'explorer'},
        {'node': 'wy/plant/downstream/a'},
        {'project': 'boilers', 'page': 'main'},
      ]) {
        expect(await no(args), isNull, reason: '$args');
      }
      expect(
        [for (final p in desk.host.opened) p.runtimeType],
        [WorkspacePlace, NodePlace, ProjectPlace],
      );
    });

    test('nothing after the client was told it took too long', () async {
      depsOf(desk.store).studioMcp.patience = const Duration(
        milliseconds: 200,
      );
      final session = FakeSession();
      await depsOf(desk.store).attach(session);
      desk.put(
        (s) => s.copyWith.site(
          grants: s.site.grants.add(
            const Grant(key: 'wy/plant/dataflows/**', level: Perm.read),
          ),
        ),
      );
      const flow = 'wy/plant/dataflows/f ▸ history';
      session.api.invokes[flow] = [
        Value.from([
          {'version': 1},
        ]),
      ];
      final gate = session.api.hold(flow);
      expect(
        await desk.call('studio_open', {'flow': 'f'}),
        {
          'error': {
            'code': 'failed',
            'message': 'Studio did not answer in time and changed nothing.',
          },
        },
      );
      gate.complete();
      await Future<void>.delayed(const Duration(milliseconds: 50));
      expect(desk.host.opened, isEmpty);

      // begun already: it says so, and goes no step further
      final slow = Completer<void>();
      desk.host.whileOpening = () => slow.future;
      final said = await desk.call('studio_open', {'flow': 'f'});
      expect('$said', contains('Studio began it'));
      slow.complete();
      await Future<void>.delayed(const Duration(milliseconds: 50));
      expect(desk.host.mayGoOn, isFalse);
      expect(
        desk.store.state.studioMcp.calls.values.first.map((c) => c.refusal),
        everyElement(McpRefusal.failed),
      );
    });

    test('a dataflow the site has', () async {
      final session = FakeSession();
      await depsOf(desk.store).attach(session);
      desk.put(
        (s) => s.copyWith.site(
          grants: s.site.grants.add(
            const Grant(key: 'wy/plant/dataflows/**', level: Perm.read),
          ),
        ),
      );
      session.api.invokes['wy/plant/dataflows/f ▸ history'] = [
        Value.from([
          {'version': 1},
        ]),
      ];
      session.api.invokes['wy/plant/dataflows/g ▸ history'] = [
        Value.from(<Object>[]),
      ];
      expect(await no({'flow': 'g'}), 'not_found');
      expect(desk.host.opened, isEmpty);
      expect(await no({'flow': 'f'}), isNull);
      expect(desk.host.opened.single, isA<FlowPlace>());
      // the editor holds a new one that was never deployed
      desk.put(
        (s) => s.copyWith.flowEditor(draft: const FlowDraft(id: 'g')),
      );
      expect(await no({'flow': 'g'}), isNull);
    });

    test('nothing the rights do not reach, nothing that is not', () async {
      expect(await no({'workspace': 'system'}), 'not_allowed');
      expect(await no({'node': 'wy/plant/sys/log_level'}), 'not_allowed');
      expect(await no({'node': 'wy/edge/downstream/a'}), 'not_allowed');
      expect(await no({'project': 'x'}), 'not_found');
      expect(await no({'project': 'boilers', 'page': 'x'}), 'not_found');
      expect(await no({}), 'invalid');
      expect(await no({'workspace': 'explorer', 'flow': 'f'}), 'invalid');
      expect(await no({'workspace': 'explorer', 'page': 'main'}), 'invalid');
      expect(desk.host.opened, isEmpty);
    });

    test('not over a dialog, not over unsaved changes', () async {
      desk.host.dialogOpen = true;
      expect(await no({'workspace': 'explorer'}), 'busy');
      desk.host.dialogOpen = false;
      desk.put(
        (s) => s.copyWith.flowEditor(
          dirty: true,
          draft: const FlowDraft(id: 'f'),
        ),
      );
      expect(await no({'workspace': 'explorer'}), 'busy');
      expect(desk.host.opened, isEmpty);
    });
  });

  group('settings', () {
    Future<Map<String, Object?>> set(
      String name,
      Object? value, [
      String? of,
    ]) => desk.call('studio_settings_set', {
      'name': name,
      'value': value,
      'of': ?of,
    });
    Object? now(Map<String, Object?> all, String name, [String? of]) =>
        (all['settings']! as List).cast<Map<String, Object?>>().singleWhere(
          (s) => s['name'] == name && s['of'] == of,
        )['value'];

    test('each is set, read again, and undone from its notice', () async {
      for (final (name, value, of) in [
        ('theme', 'light', null),
        ('language', 'uk', null),
        ('density', 'kiosk', null),
        ('panel_width', 320, PanelSlot.explorerTree.name),
        ('preview_in_front', true, 'boilers'),
      ]) {
        final before = now(await desk.call('studio_settings'), name, of);
        final r = await set(name, value, of);
        expect(r['value'], value, reason: name);
        if (name == 'preview_in_front') {
          expect(desk.host.inFront, {'boilers': true});
        } else {
          expect(now(await desk.call('studio_settings'), name, of), value);
        }
        final notice = desk.store.state.problems.notices.last;
        expect(notice.setting?.client, 'laptop');
        await desk.store.dispatchAndWait(UndoStudioSettingAction(notice.id));
        expect(now(await desk.call('studio_settings'), name, of), before);
        expect(desk.store.state.problems.notices, isEmpty);
      }
    });

    test('the same value again says nothing', () async {
      await set('theme', 'light');
      final id = desk.store.state.problems.notices.single.id;
      desk.store.dispatchSync(DismissToastAction(id));
      await set('theme', 'light');
      expect(desk.store.state.problems.notices, isEmpty);
    });

    test('one notice for a setting, back to what it was at first', () async {
      final first = desk.store.state.theme.mode;
      for (final value in ['light', 'dark', 'light']) {
        await set('theme', value);
      }
      final notice = desk.store.state.problems.notices.single;
      await desk.store.dispatchAndWait(UndoStudioSettingAction(notice.id));
      expect(desk.store.state.theme.mode, first);
    });

    test('ten changes a minute', () async {
      for (var i = 0; i < 10; i++) {
        final r = await set('theme', i.isEven ? 'light' : 'dark');
        expect(r['value'], isNotNull);
      }
      final over = await set('theme', 'light');
      expect((over['error']! as Map)['code'], 'busy');
    });

    test('nothing that is not of the list', () async {
      for (final args in [
        {'name': 'theme', 'value': 'pink'},
        {'name': 'theme', 'value': 1},
        {'name': 'theme', 'value': 'dark', 'of': 'boilers'},
        {'name': 'language', 'value': 'xx'},
        {'name': 'panel_width', 'value': 320},
        {'name': 'panel_width', 'value': 5, 'of': 'explorerTree'},
        {'name': 'preview_in_front', 'value': true, 'of': 'x'},
        {'name': 'share_views', 'value': true},
        {'name': 'theme'},
      ]) {
        expect(
          await desk.refusal('studio_settings_set', args),
          'invalid',
          reason: '$args',
        );
      }
      expect(desk.store.state.problems.notices, isEmpty);
    });
  });

  test('a picture only with the switch of the client', () async {
    const args = {'project': 'boilers', 'page': 'main'};
    expect(await desk.refusal('studio_screenshot', args), 'not_allowed');
    expect(desk.host.pictures, 0);
    final id = desk.store.state.studioMcp.clients.single.id;
    await desk.store.dispatchAndWait(SetMcpClientSeesAction(id, on: true));
    final r = await desk.ask(
      'tools/call',
      params: {'name': 'studio_screenshot', 'arguments': args},
      name: 'studio_screenshot',
    );
    final picture = (r.result['content']! as List).single as Map;
    expect(picture['type'], 'image');
    expect(picture['mimeType'], 'image/png');
    expect(desk.host.drawn?.$2, 'main');
    expect(desk.host.drawn?.$3, isNull, reason: 'a kept page is drawn whole');
    for (final none in [
      <String, Object?>{},
      {'project': 'boilers'},
      {'page': 'main'},
    ]) {
      expect(await desk.refusal('studio_screenshot', none), 'invalid');
    }
    expect(
      await desk.refusal('studio_screenshot', {'project': 'x', 'page': 'main'}),
      'not_found',
    );
  });

  test("the last 100 calls of a client, without a text of the person's; "
      'gone with it', () async {
    await desk.call('studio_projects');
    await desk.refusal('studio_project_read', {'project': 'nope'});
    final id = desk.store.state.studioMcp.clients.single.id;
    final calls = desk.store.state.studioMcp.calls[id]!;
    expect(
      [for (final c in calls) c.tool],
      [
        McpToolId.projectRead,
        McpToolId.projects,
      ],
    );
    expect(calls.first.project, 'nope');
    expect(calls.first.refusal, McpRefusal.notFound);
    await desk.store.dispatchAndWait(RemoveMcpClientAction(id));
    expect(desk.store.state.studioMcp.calls, isEmpty);
  });
}
