// Studio's MCP server (ADR 0079): who it answers, how much, and that a
// real client of the protocol works with it.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:business/redux/studio_mcp/actions/add_mcp_client_action.dart';
import 'package:business/redux/studio_mcp/actions/remove_mcp_client_action.dart';
import 'package:business/redux/studio_mcp/actions/set_mcp_client_sees_action.dart';
import 'package:business/redux/studio_mcp/actions/set_studio_mcp_enabled_action.dart';
import 'package:business/redux/studio_mcp/actions/start_studio_mcp_action.dart';
import 'package:business/wyrm/mcp/client_proof.dart';
import 'package:business/wyrm/mcp/studio_mcp.dart';
import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:mcp_dart/mcp_dart.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:storage/storage.dart';

import 'support/fake_wyrm.dart';
import 'support/mcp_desk.dart';

void main() {
  late McpDesk desk;

  setUp(() async {
    desk = await McpDesk.open();
    // what a picture is asked of
    await depsOf(desk.store).viewProjects.save(
      const StoredProject(
        id: 'a',
        title: 'A',
        manifest: 'project.json',
        docs: {'project.json': '{"wyrm_views":1,"id":"a","pages":[]}'},
      ),
      nowUs: 1,
    );
  });
  tearDown(() => desk.close());

  /// The same empty `403`, whatever the reason.
  void refusedSilently(McpReply r) {
    expect(r.status, 403);
    expect(r.body, isEmpty);
    expect(r.headers.value('www-authenticate'), isNull);
    expect(r.headers.value('access-control-allow-origin'), isNull);
  }

  const list = {'jsonrpc': '2.0', 'id': 1, 'method': 'tools/list'};

  group('who it answers', () {
    test('a client with its token', () async {
      expect((await desk.ask('tools/list')).status, 200);
    });

    test('no token, a wrong one, another scheme', () async {
      refusedSilently(await desk.send(list, withToken: false));
      refusedSilently(await desk.send(list, bearer: 'x' * 43));
      refusedSilently(await desk.send(list, bearer: ''));
      refusedSilently(
        await desk.send(
          list,
          withToken: false,
          headers: {'authorization': 'Basic ${desk.token}'},
        ),
      );
      // the hash that is kept is no token
      final kept = (await McpClients(desk.settings).read()).single;
      refusedSilently(await desk.send(list, bearer: kept.tokenSha256));
    });

    test('a token in the address is not looked at', () async {
      refusedSilently(
        await desk.send(
          list,
          withToken: false,
          path: '/mcp?token=${desk.token}',
        ),
      );
    });

    test('any origin, its own too', () async {
      for (final origin in [
        'http://evil.example',
        'http://127.0.0.1:${desk.port}',
        'null',
      ]) {
        refusedSilently(await desk.send(list, headers: {'origin': origin}));
      }
    });

    test('any host but its address', () async {
      for (final host in [
        'evil.example',
        'localhost:${desk.port}',
        '127.0.0.1',
        '127.0.0.1:1',
        '[::1]:${desk.port}',
      ]) {
        refusedSilently(await desk.send(list, host: host));
      }
    });

    test('a preflight of a browser, before anything is said', () async {
      refusedSilently(
        await desk.send(
          null,
          method: 'OPTIONS',
          withToken: false,
          headers: {'origin': 'http://evil.example'},
        ),
      );
    });

    test('a path that is not there is 403 without a token, 404 with '
        'one', () async {
      refusedSilently(await desk.send(list, path: '/x', withToken: false));
      expect((await desk.send(list, path: '/x')).status, 404);
    });

    test('a removed client, at once, its session too', () async {
      final id = await _initialize(desk);
      final service = depsOf(desk.store).studioMcp;
      expect(id, isNotEmpty);
      await desk.store.dispatchAndWait(
        RemoveMcpClientAction(desk.store.state.studioMcp.clients.single.id),
      );
      refusedSilently(await desk.ask('tools/list'));
      refusedSilently(
        await desk.send(list, headers: {'mcp-session-id': id}),
      );
      expect(desk.store.state.studioMcp.clients, isEmpty);
      expect(await McpClients(desk.settings).read(), isEmpty);
      expect(service.clientOf(const []), isNull);
    });

    test('a client removed while its tool runs gets no answer of it', () async {
      final id = desk.store.state.studioMcp.clients.single.id;
      await desk.store.dispatchAndWait(SetMcpClientSeesAction(id, on: true));
      desk.host.whileDrawing = () =>
          desk.store.dispatchAndWait(RemoveMcpClientAction(id));
      expect(
        await desk.refusal('studio_screenshot', {'project': 'a', 'page': 'b'}),
        'not_allowed',
      );
    });
  });

  group('a client that signs', () {
    final nonce = 'ab' * 32;
    const whole = {
      ...list,
      'params': {
        '_meta': {
          'io.modelcontextprotocol/protocolVersion': '2026-07-28',
          'io.modelcontextprotocol/clientInfo': {'name': 't', 'version': '1'},
          'io.modelcontextprotocol/clientCapabilities': <String, Object?>{},
        },
      },
    };

    List<int> key() => ClientProof.keyOf(desk.token);

    Future<McpReply> prove(String name, {String? of, String? host}) =>
        desk.send(
          null,
          method: 'GET',
          path: '/mcp/proof',
          withToken: false,
          host: host,
          headers: {'wyrm-client': name, 'wyrm-nonce': of ?? nonce},
        );

    Future<McpReply> signed(
      String nonce, {
      int? at,
      int? port,
      Object? body = whole,
      Object? over = whole,
      List<int>? by,
      List<int>? as,
      String path = '/mcp',
    }) {
      String header(String mac) => [
        'Wyrm id=${ClientProof.nameOf(as ?? by ?? key())}',
        'at=${at ?? DateTime.now().millisecondsSinceEpoch}',
        'nonce=$nonce',
        'mac=$mac',
      ].join(',');
      final blank = header('0' * 64);
      final mac = ClientProof(by ?? key(), port ?? desk.port).ofRequest(
        SignedRequest.of(blank)!,
        utf8.encode(jsonEncode(over)),
      );
      return desk.send(
        body,
        withToken: false,
        path: path,
        headers: {
          'authorization': blank.replaceFirst('0' * 64, mac),
          'mcp-protocol-version': '2026-07-28',
          'mcp-method': 'tools/list',
        },
      );
    }

    test('the texts are those of wyrm-mcp', () {
      // the same vector is in tools/wyrm-mcp/src/studio/proof.rs
      final key = ClientProof.keyOf('0123456789abcdef');
      final proof = ClientProof(key, 8481);
      final r = SignedRequest.of(
        'Wyrm id=${'0' * 32},at=1700000000000,nonce=$nonce,mac=${'0' * 64}',
      )!;
      expect(
        [
          ClientProof.nameOf(key),
          proof.ofStudio(nonce),
          proof.ofRequest(r, utf8.encode('{}')),
        ],
        const [
          'dd27c5633909cf998906713d8eb2387a',
          '1883fe39c1672a670d312fa5dabdacb89f6aab934ef54d77340875e65dad8b2b',
          '536bbebaacd078114d199e3ae7195d890efb5965f3bef8374a0233b35f414b40',
        ],
      );
    });

    test('Studio proves itself to a client it knows, for its port', () async {
      final r = await prove(ClientProof.nameOf(key()));
      expect(r.status, 200);
      expect(r.body, ClientProof(key(), desk.port).ofStudio(nonce));
      expect(r.body, isNot(ClientProof(key(), 1).ofStudio(nonce)));
      refusedSilently(await prove('0' * 32));
      refusedSilently(await prove(ClientProof.nameOf(key()), of: 'short'));
      refusedSilently(
        await prove(ClientProof.nameOf(key()), host: 'evil.example'),
      );
    });

    test('nothing in the settings signs a request', () async {
      final kept = (await McpClients(desk.settings).read()).single;
      final bytes = sha256.convert(utf8.encode(desk.token)).bytes;
      expect(kept.tokenSha256, '${Digest(bytes)}');
      final text = (await desk.settings.get<String>(McpClients.key))!;
      expect(text, isNot(contains(base64.encode(key()))));
      expect(text, isNot(contains('${Digest(key())}')));
      var n = 100;
      for (final k in [
        bytes,
        utf8.encode(kept.tokenSha256),
        ClientProof.keyOf(kept.tokenSha256),
        utf8.encode(kept.id),
        ClientProof.keyOf(kept.id),
      ]) {
        final nonce = '${n++}'.padLeft(64, '0');
        // under its own name, and under the client's
        refusedSilently(await signed(nonce, by: k));
        refusedSilently(await signed(nonce, by: k, as: key()));
        refusedSilently(await prove(ClientProof.nameOf(k)));
      }
      expect((await signed('9'.padLeft(64, '0'))).status, 200);
    });

    test('a signed request is taken once, as it was signed', () async {
      String n(int i) => i.toRadixString(16).padLeft(64, '0');
      expect((await signed(n(1))).status, 200);
      refusedSilently(await signed(n(1)));
      refusedSilently(await signed(n(2), over: 'another body'));
      refusedSilently(await signed(n(3), port: 1));
      refusedSilently(await signed(n(4), path: '/mcp?x=1'));
      final now = DateTime.now().millisecondsSinceEpoch;
      refusedSilently(await signed(n(5), at: now - 40000));
      refusedSilently(await signed(n(6), at: now + 40000));
      // what was refused is not used up
      expect((await signed(n(2))).status, 200);
      await desk.store.dispatchAndWait(
        RemoveMcpClientAction(desk.store.state.studioMcp.clients.single.id),
      );
      refusedSilently(await signed(n(7)));
    });
  });

  group('who has proved nothing yet', () {
    String unproved(String name, int n) => [
      'Wyrm id=$name',
      'at=${DateTime.now().millisecondsSinceEpoch}',
      'nonce=${n.toRadixString(16).padLeft(64, '0')}',
      'mac=${'0' * 64}',
    ].join(',');

    /// A request signed as [name] (null: with no token) that says it has
    /// a body and sends none.
    Future<Socket> slow(String? name, int n) async {
      final s = await Socket.connect('127.0.0.1', desk.port);
      s.write(
        [
          'POST /mcp HTTP/1.1',
          'host: 127.0.0.1:${desk.port}',
          'content-type: application/json',
          'content-length: 100',
          if (name != null) 'authorization: ${unproved(name, n)}',
          '',
          '{',
        ].join('\r\n'),
      );
      await s.flush();
      return s;
    }

    Future<String> answerOf(Socket s) async =>
        (await utf8.decodeStream(s)).split('\r\n').first;

    test('takes a few places, not those of the others', () async {
      final add = AddMcpClientAction('other');
      await desk.store.dispatchAndWait(add);
      final name = ClientProof.nameOf(ClientProof.keyOf(desk.token));
      final open = [
        for (var i = 0; i < StudioMcp.maxRequests; i++) await slow(name, i),
      ];
      final answers = [for (final s in open) answerOf(s)];
      // the others are answered while the slow ones wait
      expect((await desk.ask('tools/list')).status, 200);
      expect((await desk.ask('tools/list', bearer: add.token)).status, 200);
      final other = ClientProof.nameOf(ClientProof.keyOf(add.token!));
      expect(
        (await desk.send(
          null,
          method: 'GET',
          path: '/mcp/proof',
          withToken: false,
          headers: {'wyrm-client': other, 'wyrm-nonce': 'ab' * 32},
        )).status,
        200,
      );
      // those that got a place are cut after a few seconds, with no word
      final all = await Future.wait(answers).timeout(
        StudioMcp.proving + const Duration(seconds: 5),
      );
      int count(String status) => all.where((a) => a.contains(status)).length;
      expect(
        all.where((a) => a.isEmpty),
        hasLength(StudioMcp.maxUnprovedOfOne),
      );
      expect(
        count(' 503 '),
        StudioMcp.maxRequests - StudioMcp.maxUnprovedOfOne,
      );
      expect((await desk.ask('tools/list')).status, 200);
    });

    test('holds no place without a token', () async {
      final open = [
        for (var i = 0; i < 3 * StudioMcp.maxRequests; i++) await slow(null, i),
      ];
      final answers = [for (final s in open) answerOf(s).catchError((_) => '')];
      expect((await desk.ask('tools/list')).status, 200);
      await Future.wait(answers).timeout(
        StudioMcp.proving + const Duration(seconds: 5),
      );
    });

    test('hears no word of a body that is too large', () async {
      final name = ClientProof.nameOf(ClientProof.keyOf(desk.token));
      refusedSilently(
        await desk.send(
          List.filled(StudioMcp.maxBody + 1, 0x20),
          withToken: false,
          headers: {
            'authorization': unproved(name, 1),
          },
        ),
      );
    });
  });

  test('the token is kept nowhere: only its hash is', () async {
    final all = [
      desk.store.state.toString(),
      await desk.settings.get<String>(McpClients.key) ?? '',
    ].join();
    expect(all, isNot(contains(desk.token)));
    expect(base64Url.decode('${desk.token}='), hasLength(32));
  });

  test('at most eight clients', () async {
    for (var i = 0; i < 7; i++) {
      final add = AddMcpClientAction('c$i');
      await desk.store.dispatchAndWait(add);
      expect(add.token, isNotNull);
    }
    final ninth = AddMcpClientAction('c8');
    await desk.store.dispatchAndWait(ninth);
    expect(ninth.token, isNull);
  });

  group('how much', () {
    test('a body over 3 MiB is 413', () async {
      final r = await desk.send(List.filled(StudioMcp.maxBody + 1, 0x20));
      expect(r.status, 413);
    });

    test('what is no message, or many, is 400', () async {
      expect((await desk.send(utf8.encode('no json'))).status, 400);
      expect((await desk.send([list, list])).status, 400);
      expect(
        (await desk.send(utf8.encode('${'[' * 5000}${']' * 5000}'))).status,
        400,
      );
    });

    test('60 requests a minute, each client its own', () async {
      final add = AddMcpClientAction('other');
      await desk.store.dispatchAndWait(add);
      for (var i = 0; i < StudioMcp.maxAMinute; i++) {
        expect((await desk.ask('tools/list')).status, 200);
      }
      final over = await desk.ask('tools/list');
      expect(over.status, 429);
      expect(over.headers.value('retry-after'), '60');
      expect((await desk.ask('tools/list', bearer: add.token)).status, 200);
    });

    test('4 calls at once', () async {
      final go = Completer<void>();
      desk.host.whileDrawing = () => go.future;
      await desk.store.dispatchAndWait(
        SetMcpClientSeesAction(
          desk.store.state.studioMcp.clients.single.id,
          on: true,
        ),
      );
      Future<McpReply> picture() => desk.ask(
        'tools/call',
        params: {
          'name': 'studio_screenshot',
          'arguments': {'project': 'a', 'page': 'b'},
        },
        name: 'studio_screenshot',
      );
      final open = [for (var i = 0; i < StudioMcp.maxAtOnce; i++) picture()];
      while (desk.host.pictures < StudioMcp.maxAtOnce) {
        await Future<void>.delayed(const Duration(milliseconds: 5));
      }
      expect((await picture()).status, 429);
      go.complete();
      for (final r in await Future.wait(open)) {
        expect(r.status, 200);
      }
      expect((await picture()).status, 200);
    });

    test('4 sessions of a client: the one unused longest gives way', () async {
      final first = await _initialize(desk);
      for (var i = 0; i < StudioMcp.maxSessions; i++) {
        await _initialize(desk);
      }
      final r = await desk.send(list, headers: {'mcp-session-id': first});
      expect(r.status, 404);
    });

    test("a session is its client's alone", () async {
      final id = await _initialize(desk);
      final add = AddMcpClientAction('other');
      await desk.store.dispatchAndWait(add);
      final r = await desk.send(
        list,
        bearer: add.token,
        headers: {'mcp-session-id': id},
      );
      expect(r.status, 404);
      final mine = await desk.send(list, headers: {'mcp-session-id': id});
      expect(mine.status, 200);
      final left = await desk.send(
        null,
        method: 'DELETE',
        headers: {'mcp-session-id': id},
      );
      expect(left.status, 204);
    });

    test('no stream of its own', () async {
      expect((await desk.send(null, method: 'GET')).status, 405);
    });
  });

  group('locked and logged out', () {
    test('locked: only the status answers', () async {
      desk.put((s) => s.copyWith.device(locked: true));
      for (final t in McpToolId.values.where((t) => t != McpToolId.status)) {
        expect(await desk.refusal(t.wire), 'locked', reason: t.wire);
      }
      final status = await desk.call('studio_status');
      expect(status, {
        'version': isA<String>(),
        'logged_in': true,
        'locked': true,
      });
      expect(
        desk.store.state.studioMcp.calls.values.single.map((c) => c.refusal),
        [null, ...List.filled(McpToolId.values.length - 1, McpRefusal.locked)],
      );
    });

    test('logged out: the same', () async {
      desk.put((s) => s.copyWith.session(token: null));
      expect(await desk.refusal('studio_projects'), 'logged_out');
      expect(await desk.refusal('studio_status'), isNull);
    });

    test('locked while a tool runs: what it read is not given', () async {
      await desk.store.dispatchAndWait(
        SetMcpClientSeesAction(
          desk.store.state.studioMcp.clients.single.id,
          on: true,
        ),
      );
      desk.host.whileDrawing = () async =>
          desk.put((s) => s.copyWith.device(locked: true));
      expect(
        await desk.refusal('studio_screenshot', {'project': 'a', 'page': 'b'}),
        'locked',
      );
    });
  });

  test('it is off by default, and stops when it is switched off', () async {
    final store = fakeStore();
    expect(store.state.studioMcp.enabled, isFalse);
    expect(store.state.studioMcp.offered, isFalse);
    // no host (the web, a viewer): the switch opens no port
    await store.dispatchAndWait(SetStudioMcpEnabledAction(on: true));
    expect(store.state.studioMcp.port, isNull);

    final port = desk.port;
    await desk.store.dispatchAndWait(SetStudioMcpEnabledAction(on: false));
    expect(desk.store.state.studioMcp.port, isNull);
    await expectLater(
      Socket.connect('127.0.0.1', port),
      throwsA(isA<SocketException>()),
    );
  });

  test('a taken port gives way to another, and the state says so', () async {
    final taken = await ServerSocket.bind(InternetAddress.loopbackIPv4, 0);
    final store = fakeStore();
    await store.dispatchAndWait(
      StartStudioMcpAction(FakeStudioHost(), port: taken.port),
    );
    await store.dispatchAndWait(SetStudioMcpEnabledAction(on: true));
    expect(store.state.studioMcp.moved, isTrue);
    expect(store.state.studioMcp.port, isNot(taken.port));
    await depsOf(store).studioMcp.dispose();
    await taken.close();
  });

  test('every tool has a title and says what it does to things', () async {
    final tools = (await desk.ask('tools/list')).result['tools']! as List;
    final by = {
      for (final t in tools.cast<Map<String, Object?>>())
        t['name']! as String: t,
    };
    expect(by.keys, {for (final t in McpToolId.values) t.wire});
    for (final MapEntry(:key, :value) in by.entries) {
      final hints = value['annotations']! as Map<String, Object?>;
      expect(value['title'], isNotEmpty, reason: key);
      final changes = const {
        'studio_open',
        'studio_settings_set',
        'studio_draft',
      }.contains(key);
      expect(hints['readOnlyHint'], !changes, reason: key);
      expect(hints['destructiveHint'], false, reason: key);
      expect(hints['openWorldHint'], false, reason: key);
    }
  });

  group('a client of the protocol', () {
    Future<McpClient> connect() async {
      final client = McpClient(const Implementation(name: 't', version: '1'));
      await client.connect(
        StreamableHttpClientTransport(
          Uri.parse('http://127.0.0.1:${desk.port}/mcp'),
          opts: StreamableHttpClientTransportOptions(
            requestInit: {
              'headers': {'Authorization': 'Bearer ${desk.token}'},
            },
          ),
        ),
      );
      return client;
    }

    test('lists the projects and changes the theme', () async {
      final client = await connect();
      final listed = await client.callTool(
        const CallToolRequest(name: 'studio_projects'),
      );
      expect(jsonDecode((listed.content.single as TextContent).text), {
        'projects': [containsPair('id', 'a')],
      });
      final set = await client.callTool(
        const CallToolRequest(
          name: 'studio_settings_set',
          arguments: {'name': 'theme', 'value': 'light'},
        ),
      );
      expect(set.isError, isFalse);
      expect(desk.store.state.theme.mode.name, 'light');
      await client.close();
    });
  });
}

/// `initialize` of an older client; its session.
Future<String> _initialize(McpDesk desk) async {
  final r = await desk.send({
    'jsonrpc': '2.0',
    'id': 1,
    'method': 'initialize',
    'params': {
      'protocolVersion': '2025-06-18',
      'capabilities': <String, Object?>{},
      'clientInfo': {'name': 'old', 'version': '1'},
    },
  });
  expect(r.status, 200);
  await desk.send(
    {'jsonrpc': '2.0', 'method': 'notifications/initialized'},
    headers: {'mcp-session-id': r.headers.value('mcp-session-id')!},
  );
  return r.headers.value('mcp-session-id')!;
}
