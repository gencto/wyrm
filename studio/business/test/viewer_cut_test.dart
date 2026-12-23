// The session for one project (ADR 0078): what it reaches, read from what
// the published pages bind, and *Open in browser* that hands it over.
import 'dart:convert';
import 'dart:io';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/drop_unserved_actions_action.dart';
import 'package:business/redux/views/actions/open_view_in_browser_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_share_action.dart';
import 'package:business/wyrm/failures.dart';
import 'package:business/wyrm/views/viewer_cut.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/error_hint.dart';
import 'package:models/view_project_content.dart';
import 'package:models/view_project_meta.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// A page of [parts] under a column, as its A2UI lines.
String _page(List<Map<String, Object?>> parts) => [
  jsonEncode({
    'version': 'v0.9.1',
    'createSurface': {'surfaceId': 's', 'catalogId': 'wyrm:views/0.1'},
  }),
  jsonEncode({
    'version': 'v0.9.1',
    'updateComponents': {
      'surfaceId': 's',
      'components': [
        {
          'id': 'root',
          'component': 'Column',
          'children': [
            for (final p in parts)
              if (p['inner'] != true) p['id'],
          ],
        },
        for (final p in parts) {...p}..remove('inner'),
      ],
    },
  }),
].join('\n');

Map<String, Object?> _value(String id, String path) => {
  'id': id,
  'component': 'Text',
  'text': {'path': path},
};

Map<String, Object?> _button(String id, Object key, {String? invoke}) => {
  'id': id,
  'component': 'Button',
  'action': {
    'event': {
      'name': invoke == null ? 'wyrm.set' : 'wyrm.invoke',
      'context': {
        'key': key,
        if (invoke == null) 'value': 1 else 'action': invoke,
      },
    },
  },
};

ViewProjectContent _project(
  List<Map<String, Object?>> parts, {
  Map<String, String> params = const {},
}) => ViewProjectContent(
  id: 'p',
  title: 'P',
  manifest: 'p.project.json',
  docs: {
    'p.project.json': jsonEncode({
      'wyrm_views': 1,
      'id': 'p',
      'title': 'P',
      'pages': [
        {
          'id': 'one',
          'doc': 'one.jsonl',
          'params': {
            for (final e in params.entries) e.key: {'under': e.value},
          },
        },
      ],
    }),
    'one.jsonl': _page(parts),
  }.lock,
);

/// Studio locked, and nothing else.
class _Lock extends ReduxAction<AppState> {
  @override
  AppState reduce() => state.copyWith.device(locked: true);
}

void main() {
  group('what a session for one project reaches', () {
    test('a value and the target of an action are their nodes, a list and a '
        'parameter are what is below theirs', () {
      final cut = viewerCutOf(
        artifacts: true,
        _project(
          [
            _value('t', '/wy/s/downstream/plc/d1/temp'),
            _button('b', 'wy/s/downstream/plc/d1/sp'),
            {
              'id': 'list',
              'component': 'Column',
              'children': {
                'path': '/wy/s/downstream/bac/sim/~children',
                'componentId': 'row',
              },
            },
            {..._value('row', 'temp'), 'inner': true},
            _value('p', '{device}/temp'),
            _value('in', '/wy/s/downstream/bac/sim/d9/temp'),
          ],
          params: {'device': 'wy/s/downstream/knx/bus'},
        ),
      );
      expect(cut.keys, {
        'wy/s/downstream/knx/bus/**',
        'wy/s/downstream/bac/sim/**',
        'wy/s/downstream/plc/d1/temp',
        'wy/s/downstream/plc/d1/sp',
      });
      expect(cut.commands, isTrue);
      expect(cut.unserved, isEmpty);
      expect(cut.tooWide, isNull);
    });

    test('a page that only shows has no command', () {
      final cut = viewerCutOf(
        artifacts: true,
        _project([_value('t', '/wy/s/storage/a')]),
      );
      expect(cut.commands, isFalse);
      expect(cut.keys, ['wy/s/storage/a']);
    });

    test('a key the gateway takes in no such session is named', () {
      for (final key in ['wy/s', 'wy/s/downstream/a/*', r'wy/s/storage/$a']) {
        expect(
          viewerCutOf(artifacts: true, _project([_button('b', key)])).tooWide,
          key,
          reason: key,
        );
      }
    });

    test('a key is measured in bytes', () {
      final key = 'wy/s/storage/${'ї' * 300}';
      expect(
        viewerCutOf(artifacts: true, _project([_button('b', key)])).tooWide,
        key,
      );
    });

    test('the actions that need the rights of a full log-in are named, also '
        'in a list and on a page with a parameter', () {
      final cut = viewerCutOf(
        artifacts: true,
        _project(
          [
            _button('a', 'wy/s/downstream/alarm', invoke: 'ack_all'),
            _button('ok', 'wy/s/downstream/plc', invoke: 'ack_all'),
            {
              'id': 'list',
              'component': 'Column',
              'children': {
                'path': '/wy/s/dataflows/~children',
                'componentId': 'row',
              },
            },
            {
              ..._button('row', {'path': r'$key'}, invoke: 'trigger'),
              'inner': true,
            },
          ],
        ),
      );
      expect(cut.unserved, [
        'wy/s/downstream/alarm ack_all',
        'wy/s/dataflows/* trigger',
      ]);
      expect(
        viewerCutOf(
          artifacts: true,
          _project(
            [
              _button('b', {'path': r'$key'}, invoke: 'rename'),
            ],
            params: {'folder': 'wy/s/storage/a'},
          ),
        ).unserved,
        ['wy/s/storage/a/* rename'],
      );
    });

    test('which actions', () {
      expect(servedByCut('wy/s/downstream/dql', 'run'), isFalse);
      expect(servedByCut('wy/s/downstream/scheduler/a', 'add_target'), isFalse);
      expect(servedByCut('wy/s/dataflows/f', 'watch'), isFalse);
      expect(servedByCut('wy/s/storage/a', 'duplicate'), isFalse);
      expect(servedByCut('wy/s/storage/a', 'remove'), isTrue);
      expect(servedByCut('wy/s/downstream/plc/d1', 'run'), isTrue);
    });
  });

  group('Open in browser', () {
    late Directory root;
    late FakeSession session;
    late FakeLogin login;
    late FakeWebBrowser browser;
    late Store<AppState> store;

    FakeViewers viewers() => session.viewers as FakeViewers;

    /// A published project `boiler` of [parts], shared.
    Future<void> shared(
      List<Map<String, Object?>> parts, {
      bool writes = true,
    }) async {
      await store.dispatchAndWait(
        CreateViewProjectAction(
          ViewProjectMeta(title: 'Boiler', writes: writes),
        ),
      );
      final deps = depsOf(store);
      final kept = (await deps.viewProjects.read('boiler'))!;
      final doc = kept.docs.keys.singleWhere((f) => f.endsWith('.jsonl'));
      await deps.viewProjects.save(
        StoredProject(
          id: kept.id,
          title: kept.title,
          manifest: kept.manifest,
          docs: {...kept.docs, doc: _page(parts)},
        ),
        nowUs: 0,
      );
      await store.dispatchAndWait(PublishViewProjectAction('boiler'));
    }

    setUp(() async {
      HttpOverrides.global = null;
      root = Directory.systemTemp.createTempSync('viewers');
      File('${root.path}/index.html').writeAsStringSync('<html></html>');
      session = FakeSession();
      browser = FakeWebBrowser();
      login = FakeLogin(session: session)
        ..info_ = const GatewayInfo(
          site: 'central',
          version: '0.5.0',
          tls: true,
          features: GatewayFeatures(viewerSession: true),
        );
      store = fakeStore(
        settings: InMemoryKeyValueStorage(),
        login: login,
        webBrowser: browser,
        viewerRoot: root.path,
      );
      final deps = depsOf(store);
      await deps.attach(session);
      await deps.viewerShare.setPort(0);
      await deps.viewerShare.attach(session.base.uri, HttpClient.new);
      await store.dispatchAndWait(SetViewShareAction(on: true));
    });

    tearDown(() async {
      await depsOf(store).viewerShare.dispose();
      root.deleteSync(recursive: true);
    });

    Future<Object?> open({bool anyway = false}) async =>
        (await store.dispatchAndWait(
          OpenViewInBrowserAction('boiler', anyway: anyway),
        )).originalError;

    test('the browser gets a session cut to the published pages', () async {
      await shared([
        _value('t', '/wy/central/storage/a'),
        _button('b', 'wy/central/storage/b'),
      ]);
      expect(await open(), isNull);
      final cut = viewers().cuts.single;
      expect(cut.project, 'boiler');
      expect(cut.keys, {'wy/central/storage/a', 'wy/central/storage/b'});
      expect(cut.write, isTrue);
      expect(browser.opened, hasLength(1));
      expect('${browser.opened.single}', isNot(contains('cut-1')));
    });

    test('a project that may not set values gets a session that only '
        'reads', () async {
      await shared([
        _value('t', '/wy/central/storage/a'),
        _button('b', 'wy/central/downstream/alarm', invoke: 'ack_all'),
      ], writes: false);
      expect(await open(), isNull);
      expect(viewers().cuts.single.write, isFalse);
      expect(browser.opened, hasLength(1));
    });

    test('a refused cut is said; nothing is opened in its place', () async {
      await shared([_value('t', '/wy/central/storage/a')]);
      viewers().fails['cut'] = WyrmException.of(Status.disconnected, 'busy');
      expect(await open(), isA<StudioException>());
      expect(browser.opened, isEmpty);
    });

    test('a gateway that does not say what it serves gets nothing handed '
        'over', () async {
      await shared([_value('t', '/wy/central/storage/a')]);
      login.info_ = null;
      final e = await open();
      expect(
        (e! as StudioException).error.hint,
        const ErrorHint.gatewaySilent(),
      );
      expect(viewers().cuts, isEmpty);
      expect(browser.opened, isEmpty);
    });

    test('a gateway without these sessions is asked for none, and nothing is '
        'said', () async {
      await shared([_value('t', '/wy/central/storage/a')]);
      login.info_ = const GatewayInfo(
        site: 'central',
        version: '0.4.0',
        tls: true,
      );
      expect(await open(), isNull);
      expect(viewers().cuts, isEmpty);
    });

    test('Studio locked meanwhile: the session goes nowhere', () async {
      await shared([_value('t', '/wy/central/storage/a')]);
      store.dispatchSync(_Lock());
      expect(await open(), isNull);
      expect(viewers().cuts, hasLength(1));
      expect(browser.opened, isEmpty);
    });

    test('a project that reads nothing is said', () async {
      await shared([
        {'id': 't', 'component': 'Text', 'text': 'Hello'},
      ]);
      expect(
        (await open() as StudioException?)?.error.hint,
        const ErrorHint.viewReadsNothing(),
      );
      expect(viewers().cuts, isEmpty);
      expect(browser.opened, isEmpty);
    });

    test('actions the session does not serve: the person is asked first, and '
        'may go on', () async {
      await shared([
        _button('b', 'wy/central/downstream/alarm', invoke: 'ack_all'),
      ]);
      expect(await open(), isNull);
      expect(viewers().cuts, isEmpty);
      expect(store.state.views.unservedActions, [
        'wy/central/downstream/alarm ack_all',
      ]);
      store.dispatchSync(DropUnservedActionsAction());
      expect(store.state.views.unservedActions, isEmpty);
      await open();
      expect(await open(anyway: true), isNull);
      expect(viewers().cuts, hasLength(1));
      expect(browser.opened, hasLength(1));
      expect(store.state.views.unservedActions, isEmpty);
    });
  });
}
