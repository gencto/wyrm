// Drives test_driver/studio_mcp_app.dart: a client that knows only
// `wyrm-mcp --studio` proposes a page, it waits in the inbox, a press of
// *Accept* on Studio's screen puts it into the project, and the client hears
// of it; a second one is declined with a word (ADR 0058, part H).
//
//   cargo build -p wyrm-mcp
//   cargo run -p wyrm-gateway --example gateway_dev      # PORT=<n>
//   cd studio/app && WYRM_MCP=../../target/debug/wyrm-mcp \
//     flutter drive -d macos \
//     --target=test_driver/studio_mcp_app.dart \
//     --driver=test_driver/studio_mcp_app_test.dart \
//     --dart-define=WYRM_GATEWAY=http://127.0.0.1:<n>
//
// The pictures the client gets are in build/studio-mcp/.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter_driver/flutter_driver.dart';
import 'package:test/test.dart';

const _p0 = 'wy/test/downstream/mock/g0/p0';
const _p1 = 'wy/test/downstream/mock/g1/p1';

/// `wyrm-mcp` as an MCP client starts it.
final class _Client {
  _Client(this._process)
    : _lines = StreamIterator(
        _process.stdout.transform(utf8.decoder).transform(const LineSplitter()),
      );

  static Future<_Client> start(String address, String token) async {
    final c = _Client(
      await Process.start(
        Platform.environment['WYRM_MCP']!,
        ['--studio', address],
        environment: {'WYRM_STUDIO_TOKEN': token},
      ),
    );
    c._process.stderr.listen(stderr.add);
    await c.ask('initialize', {
      'protocolVersion': '2025-11-25',
      'capabilities': <String, Object?>{},
      'clientInfo': {'name': 'drive', 'version': '1'},
    });
    c._send({'method': 'notifications/initialized'});
    return c;
  }

  final Process _process;
  final StreamIterator<String> _lines;
  var _id = 0;

  void _send(Map<String, Object?> m) =>
      _process.stdin.writeln(jsonEncode({'jsonrpc': '2.0', ...m}));

  Future<Map<String, Object?>> ask(
    String method,
    Map<String, Object?> params,
  ) async {
    final id = ++_id;
    _send({'id': id, 'method': method, 'params': params});
    while (await _lines.moveNext()) {
      final m = jsonDecode(_lines.current) as Map<String, Object?>;
      if (m['id'] == id) {
        return m['result']! as Map<String, Object?>;
      }
    }
    fail('wyrm-mcp ended');
  }

  Future<Map<String, Object?>> _content(
    String tool,
    Map<String, Object?> args,
  ) async {
    final r = await ask('tools/call', {'name': tool, 'arguments': args});
    return (r['content']! as List).single as Map<String, Object?>;
  }

  Future<Map<String, Object?>> call(
    String tool, [
    Map<String, Object?> args = const {},
  ]) async {
    final text = (await _content(tool, args))['text']! as String;
    // ignore: avoid_print, the driver's output is read by the person.
    print('$tool: ${text.length > 700 ? '${text.substring(0, 700)}…' : text}');
    return jsonDecode(text) as Map<String, Object?>;
  }

  Future<void> picture(String name, Map<String, Object?> args) async {
    final c = await _content('studio_screenshot', args);
    expect(c['type'], 'image', reason: '$c');
    final file = File('build/studio-mcp/$name.png');
    await file.parent.create(recursive: true);
    await file.writeAsBytes(base64Decode(c['data']! as String));
  }

  void stop() => _process.kill();
}

void main() {
  late FlutterDriver driver;
  late _Client client;

  setUpAll(() async {
    driver = await FlutterDriver.connect();
    final [address, token] = (await driver.requestData(
      'ready',
      timeout: const Duration(seconds: 60),
    )).split(' ');
    client = await _Client.start(address, token);
  });
  tearDownAll(() async {
    client.stop();
    await driver.close();
  });

  Map<String, Object?> value(String id, String label, String key) => {
    'id': id,
    'component': 'Value',
    'label': label,
    'value': {'path': '/$key'},
  };

  test('a page proposed, accepted, in the project; another declined', () async {
    await client.call('studio_status');
    await client.call('studio_settings_set', {
      'name': 'language',
      'value': 'en',
    });
    final all = await client.call('studio_projects');
    final project = ((all['projects']! as List).first as Map)['id']! as String;
    Map<String, Object?> draft(
      String page,
      String key, {
      String title = 'Mock levels',
    }) => {
      'title': title,
      'why': 'Two points of the mock link at a glance.',
      'project': project,
      'changes': [
        {
          'kind': 'page',
          'page': page,
          'base': null,
          'title': 'Mock levels',
          'doc': [
            {
              'version': 'v0.9.1',
              'createSurface': {
                'surfaceId': page,
                'catalogId': 'wyrm:views/0.1',
              },
            },
            {
              'version': 'v0.9.1',
              'updateComponents': {
                'surfaceId': page,
                'components': [
                  {
                    'id': 'root',
                    'component': 'Column',
                    'children': ['head', 'now', 'trend'],
                  },
                  {
                    'id': 'head',
                    'component': 'Text',
                    'text': 'Mock levels',
                    'variant': 'h2',
                  },
                  {
                    'id': 'now',
                    'component': 'Row',
                    'children': ['one', 'two'],
                  },
                  value('one', 'Group 0', _p0),
                  value('two', 'Group 1', key),
                  {
                    'id': 'trend',
                    'component': 'Trend',
                    'series': [
                      {'path': '/$_p0'},
                    ],
                  },
                ],
              },
            },
          ],
        },
      ],
    };

    // a key nobody has: said before anything is proposed
    final wrong = await client.call(
      'studio_draft_check',
      draft('levels', '${_p1}x'),
    );
    expect(wrong['ok'], isFalse);
    final checked = await client.call(
      'studio_draft_check',
      draft('levels', _p1),
    );
    expect(checked['ok'], isTrue);

    final id =
        (await client.call('studio_draft', draft('levels', _p1)))['id']!
            as String;
    Future<Map<Object?, Object?>> status(String id) async =>
        ((await client.call('studio_draft_status', {'id': id}))['drafts']!
                    as List)
                .single
            as Map;
    expect((await status(id))['state'], 'waiting');
    final before = await client.call('studio_project_read', {
      'project': project,
      'page': 'levels',
    });
    expect(before, contains('error'));
    await client.picture('draft', {'draft': id});

    await driver.runUnsynchronized(() async {
      await client.call('studio_open', {'draft': id});
      await driver.waitFor(find.text('“Mock levels”'));
      await Future<void>.delayed(const Duration(seconds: 2));
      await File(
        'build/studio-mcp/inbox.png',
      ).writeAsBytes(await driver.screenshot());
      await driver.tap(find.text('Accept'));
      await driver.waitFor(find.text('Undo'));
      expect((await status(id))['state'], 'accepted');
      final page = await client.call('studio_project_read', {
        'project': project,
        'page': 'levels',
      });
      expect(page['text'], contains(_p1));
      await client.picture('accepted', {'project': project, 'page': 'levels'});

      final no =
          (await client.call(
                'studio_draft',
                draft('again', _p1, title: 'Second page'),
              ))['id']!
              as String;
      // the client does not take the page from under the person's hand
      final busy = await client.call('studio_open', {'draft': no});
      expect((busy['error']! as Map)['code'], 'busy');
      await driver.tap(find.text('“Second page”'));
      await driver.tap(find.text('Decline'));
      await driver.tap(find.byType('TextField'));
      await driver.enterText('One page is enough');
      await driver.tap(
        find.descendant(
          of: find.descendant(
            of: find.byType('ReasonDialog'),
            matching: find.byType('Row'),
          ),
          matching: find.text('Decline'),
          firstMatchOnly: true,
        ),
      );
      for (var i = 0; (await status(no))['state'] == 'waiting' && i < 20; i++) {
        await Future<void>.delayed(const Duration(milliseconds: 250));
      }
      final said = await status(no);
      expect((said['state'], said['said']), ('declined', 'One page is enough'));
    });
  }, timeout: const Timeout(Duration(minutes: 3)));
}
