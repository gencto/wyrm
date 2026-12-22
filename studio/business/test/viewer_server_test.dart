// Studio's web server for published views (ADR 0057): the project for a
// viewer the gateway knows, the gateway passed through, the viewer's
// files.
import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math' show Random;
import 'dart:typed_data';

import 'package:business/wyrm/views/view_access.dart';
import 'package:business/wyrm/views/viewer_handoff.dart';
import 'package:business/wyrm/views/viewer_server.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wyrm_client/wyrm_client.dart';

/// What the stand-in gateway saw of one request.
final class _Seen {
  _Seen(this.method, this.uri, this.headers, this.body);

  final String method;
  final Uri uri;
  final HttpHeaders headers;
  final List<int> body;
}

/// A gateway on loopback: `/api/me` knows the session `good` (an
/// operator in the group `ot`) and `boss` (an admin); `/api/ws` sends
/// every frame back and closes with 4001 on the text `end`; anything
/// else answers 403 with the bytes `no`.
final class _Gateway {
  late final HttpServer server;
  final seen = <_Seen>[];
  final tickets = <String?>[];

  Uri get base => Uri.parse('http://127.0.0.1:${server.port}');

  Future<void> start() async {
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    server.listen((r) => unawaited(_serve(r)));
  }

  /// How many frames of the answer to `flood` were taken off its hands.
  var flooded = 0;
  static const floodFrames = 1024;

  /// 64 MiB in frames that do not compress, the first two bytes their
  /// number; it makes the next frame only when the last one was taken.
  Stream<List<int>> _flood() async* {
    final random = Random(1);
    final noise = [for (var i = 0; i < 64 * 1024; i++) random.nextInt(256)];
    for (var n = 0; n < floodFrames; n++) {
      flooded = n + 1;
      yield Uint8List.fromList(noise)
        ..[0] = n >> 8
        ..[1] = n & 0xff;
    }
  }

  Future<void> _serve(HttpRequest r) async {
    if (r.uri.path == '/api/ws') {
      tickets.add(r.uri.queryParameters['ticket']);
      final ws = await WebSocketTransformer.upgrade(
        r,
        // the flood's bytes are noise: packing them only costs time
        compression: CompressionOptions.compressionOff,
      );
      ws.listen((m) {
        if (m == 'flood') {
          unawaited(ws.addStream(_flood()));
        } else if (m == 'end') {
          unawaited(ws.close(4001, 'session ended'));
        } else {
          ws.add(m);
        }
      });
      return;
    }
    final List<int> body;
    try {
      body = await r.fold(<int>[], (all, chunk) => all..addAll(chunk));
    } on HttpException {
      // the caller gave the request up
      return;
    }
    seen.add(_Seen(r.method, r.uri, r.headers, body));
    if (r.uri.path == '/api/me') {
      final who = switch (r.headers.value('authorization')) {
        'Bearer good' => ('ann', 'write', 'wy/plant/downstream/**'),
        'Bearer boss' => ('root', 'config', 'wy/**'),
        _ => null,
      };
      if (who == null) {
        r.response.statusCode = HttpStatus.unauthorized;
      } else {
        r.response
          ..headers.contentType = ContentType('application', 'cbor')
          ..add(
            VMap({
              'sub': VStr(who.$1),
              'roles': const VArray([]),
              'grants': VArray([
                VMap({'k': VStr(who.$3), 'p': VStr(who.$2)}),
              ]),
              'max': VStr(who.$2),
              'exp': const VInt(4102444800),
              'site': const VStr('plant'),
              'groups': const VArray([VStr('ot')]),
            }).toCbor(),
          );
      }
    } else {
      r.response
        ..statusCode = HttpStatus.forbidden
        ..headers.contentType = ContentType('application', 'cbor')
        ..headers.set('set-cookie', 'a=b')
        ..add(utf8.encode('no'));
    }
    await r.response.close();
  }
}

void main() {
  late _Gateway gateway;
  late ViewerServer server;
  late HttpClient client;
  late Directory root;
  final asked = <(String, ProjectViewer)>[];

  Uri at(String path) => Uri.parse('http://127.0.0.1:${server.port}$path');

  Future<(int, String, HttpHeaders)> get(
    String path, {
    String? bearer,
    String? host,
  }) async {
    final req = await client.getUrl(at(path));
    if (bearer != null) {
      req.headers.set('authorization', 'Bearer $bearer');
    }
    if (host != null) {
      req.headers.set('host', host);
    }
    final resp = await req.close();
    return (
      resp.statusCode,
      await utf8.decodeStream(resp),
      resp.headers,
    );
  }

  setUp(() async {
    HttpOverrides.global = null;
    gateway = _Gateway();
    await gateway.start();
    root = Directory.systemTemp.createTempSync('viewer');
    File('${root.path}/index.html').writeAsStringSync('<viewer>');
    File('${root.path}/main.dart.wasm').writeAsBytesSync([0, 97, 115, 109]);
    File('${root.path}/.secret').writeAsStringSync('hidden');
    asked.clear();
    client = HttpClient();
    server = ViewerServer(
      gateway: gateway.base,
      client: HttpClient(),
      webRoot: root,
      project: (id, who) async {
        asked.add((id, who));
        // `boiler` is open to the group `ot`; `vault` to admins only
        final open = id == 'boiler' ? who.groups.contains('ot') : who.admin;
        return id == 'none' || !open ? null : servedJson({'id': id});
      },
    );
    await server.start();
  });

  tearDown(() async {
    client.close(force: true);
    await server.stop();
    await gateway.server.close(force: true);
    root.deleteSync(recursive: true);
  });

  test('a project is served to a viewer the gateway knows and the project '
      'is open to; every refusal is the same 404', () async {
    final (status, body, headers) = await get(
      '/viewer/api/projects/boiler',
      bearer: 'good',
    );
    expect((status, body), (200, '{"id":"boiler"}'));
    expect(headers.contentType?.mimeType, 'application/json');
    expect(headers.value('cache-control'), 'no-store');
    // Who the gateway said the session is, not what the request claimed.
    expect(asked.single.$1, 'boiler');
    expect(asked.single.$2.groups, ['ot']);
    expect(asked.single.$2.admin, isFalse);

    final refusals = [
      await get('/viewer/api/projects/boiler'),
      await get('/viewer/api/projects/boiler', bearer: 'stolen'),
      await get('/viewer/api/projects/vault', bearer: 'good'),
      await get('/viewer/api/projects/none', bearer: 'boss'),
    ];
    expect([for (final r in refusals) (r.$1, r.$2)], List.filled(4, (404, '')));
    // No session, or one the gateway does not know: the project is not
    // even looked up.
    expect([for (final a in asked) a.$1], ['boiler', 'vault', 'none']);

    final (admin, _, _) = await get(
      '/viewer/api/projects/vault',
      bearer: 'boss',
    );
    expect(admin, 200);
  });

  test('a request to /api goes to the gateway as it came, with nothing '
      'added, and its answer comes back', () async {
    final req = await client.postUrl(at('/api/login?x=1&y=a%2Fb'));
    req.headers
      ..set('authorization', 'Bearer mine')
      ..set('cookie', 'studio=1')
      ..contentType = ContentType('application', 'cbor');
    final sent = Uint8List.fromList([1, 2, 3, 250]);
    req
      ..contentLength = sent.length
      ..add(sent);
    final resp = await req.close();
    final body = await resp.fold(<int>[], (all, c) => all..addAll(c));

    expect((resp.statusCode, utf8.decode(body)), (403, 'no'));
    expect(resp.headers.contentType?.mimeType, 'application/cbor');
    expect(resp.headers.value('set-cookie'), isNull);

    final seen = gateway.seen.single;
    expect((seen.method, seen.uri.path), ('POST', '/api/login'));
    expect(seen.uri.query, 'x=1&y=a%2Fb');
    expect(seen.body, sent);
    expect(seen.headers.value('authorization'), 'Bearer mine');
    expect(seen.headers.contentType?.mimeType, 'application/cbor');
    expect(seen.headers.value('cookie'), isNull);

    // A request without a session gets none from Studio.
    await get('/api/me');
    expect(gateway.seen.last.headers.value('authorization'), isNull);
  });

  test('the WebSocket is passed both ways, with the ticket and the '
      "gateway's close code", () async {
    final ws = await WebSocket.connect(
      'ws://127.0.0.1:${server.port}/api/ws?ticket=t-1',
    );
    addTearDown(ws.close);
    final got = <Object?>[];
    final done = Completer<void>();
    ws
      ..listen(got.add, onDone: done.complete)
      ..add([9, 8, 7])
      ..add('end');
    await done.future.timeout(const Duration(seconds: 5));

    expect(gateway.tickets, ['t-1']);
    expect(got, [
      [9, 8, 7],
    ]);
    expect(ws.closeCode, 4001);
  });

  group('a viewer that does not read', () {
    late WebSocket ws;
    late StreamSubscription<Object?> reading;
    final got = <int>[];

    /// Asks for the flood, reads nothing, and waits until no more of it
    /// is taken.
    Future<void> stall() async {
      got.clear();
      ws = await WebSocket.connect(
        'ws://127.0.0.1:${server.port}/api/ws?ticket=t1',
        compression: CompressionOptions.compressionOff,
      );
      reading = ws.listen((m) {
        if (m is List<int>) {
          got.add(m[0] << 8 | m[1]);
        }
      })..pause();
      ws.add('flood');
      var before = -1;
      while (gateway.flooded == 0 || gateway.flooded != before) {
        before = gateway.flooded;
        await Future<void>.delayed(const Duration(milliseconds: 500));
      }
    }

    test('holds the gateway back; nothing is lost when it reads on', () async {
      await stall();
      // what the sockets' own buffers hold, not the whole answer
      expect(gateway.flooded, lessThan(_Gateway.floodFrames ~/ 2));
      reading.resume();
      while (got.length < _Gateway.floodFrames) {
        await Future<void>.delayed(const Duration(milliseconds: 20));
      }
      expect(got, [for (var n = 0; n < _Gateway.floodFrames; n++) n]);
      await ws.close();
    });

    test('does not hold up a stop', () async {
      await stall();
      await server.stop().timeout(const Duration(seconds: 5));
      expect(server.port, isNull);
      reading.resume();
      await ws.close();
    });

    tearDown(() => reading.cancel());
  });

  test("the viewer's files: a file by its name, the page for any other "
      'path, nothing above the build and no hidden file', () async {
    final (status, body, headers) = await get('/viewer/main.dart.wasm');
    expect(status, 200);
    expect(headers.contentType?.mimeType, 'application/wasm');
    expect(body.length, 4);

    for (final path in ['/viewer/boiler', '/viewer/boiler/page2', '/viewer/']) {
      final (s, page, h) = await get(path);
      expect((s, page), (200, '<viewer>'), reason: path);
      expect(h.contentType?.mimeType, 'text/html');
    }
    expect((await get('/viewer/.secret')).$2, '<viewer>');
    // A separator inside a segment (`%2F`, `%5C`) names no file of the
    // build: a file beside the build is not read through it.
    final beside = File('${root.parent.path}/beside-${root.path.hashCode}')
      ..writeAsStringSync('outside');
    addTearDown(beside.deleteSync);
    final name = beside.uri.pathSegments.last;
    for (final path in [
      '/viewer/x%2F..%2F..%2F$name',
      '/viewer/..%2F$name',
      '/viewer/x%5C..%5C..%5C$name',
    ]) {
      expect((await get(path)).$2, isNot('outside'), reason: path);
    }
    // A link in the build that leads out of it is not followed.
    Link('${root.path}/out').createSync(beside.path);
    expect((await get('/viewer/out')).$2, '<viewer>');
    expect((await get('/viewer/%2E%2E/%2E%2E/etc/hosts')).$1, 404);
    expect((await get('/other')).$1, 404);
  });

  test('a request that names another host is refused', () async {
    final (status, _, _) = await get(
      '/viewer/api/projects/boiler',
      bearer: 'good',
      host: 'evil.example:${server.port}',
    );
    expect(status, 404);
    expect(asked, isEmpty);
    expect((await get('/api/me', host: 'evil.example')).$1, 404);
    expect(gateway.seen, isEmpty);
    // `localhost` is this server too.
    expect(
      (await get('/viewer/boiler', host: 'localhost:${server.port}')).$1,
      200,
    );
  });

  test('it listens on loopback only', () async {
    expect(server.port, isNotNull);
    final other = NetworkInterface.list().then(
      (all) => [
        for (final i in all)
          for (final a in i.addresses)
            if (!a.isLoopback && a.type == InternetAddressType.IPv4) a,
      ],
    );
    for (final address in await other) {
      await expectLater(
        Socket.connect(
          address,
          server.port!,
          timeout: const Duration(seconds: 1),
        ),
        throwsA(isA<SocketException>()),
        reason: '${address.address} must not answer',
      );
    }
  });

  group('Open in browser', () {
    Future<(int, String)> give(
      Object? body, {
      String? origin,
      String method = 'POST',
    }) async {
      final req = await client.openUrl(method, at(viewerHandoffPath));
      if (origin != null) {
        req.headers.set('origin', origin);
      }
      if (body is String) {
        req.write(body);
      }
      final resp = await req.close();
      return (resp.statusCode, await utf8.decodeStream(resp));
    }

    String codeOf(Uri link) => handoffCodeOf(link)!;
    const held = '{"session":"s-1","exp":1800000000}';

    test('a code gives the session once, to this computer, and the '
        'gateway never sees it', () async {
      final link = server.openLink('boiler room', held)!;
      expect(link.origin, 'http://127.0.0.1:${server.port}');
      expect(link.pathSegments, ['viewer', 'boiler room']);
      final own = link.origin;

      final (status, text) = await give(
        utf8.decode(handoffAsk(codeOf(link))),
        origin: own,
      );
      expect(status, 200);
      expect(heldSessionOf(text)?.session, 's-1');

      final (again, nothing) = await give(
        utf8.decode(handoffAsk(codeOf(link))),
        origin: own,
      );
      expect((again, nothing), (404, ''));
      expect(gateway.seen, isEmpty);
    });

    test('every other asking is the same 404 and spends nothing', () async {
      final link = server.openLink('boiler', held)!;
      final ask = utf8.decode(handoffAsk(codeOf(link)));
      expect((await give('{"code":"guess"}')).$1, 404);
      expect((await give('not json')).$1, 404);
      expect((await give(null)).$1, 404);
      expect((await give(null, method: 'GET')).$1, 404);
      // a page of another site names its own origin
      expect((await give(ask, origin: 'https://evil.example')).$1, 404);
      // another page of this computer, on another port
      expect((await give(ask, origin: 'http://127.0.0.1:1')).$1, 404);
      expect(
        (await give(ask, origin: 'http://localhost:${server.port}')).$1,
        404,
      );
      expect((await give('{"code":"${'x' * 300}"}')).$1, 404);
      // the code is still good for its tab
      expect((await give(ask)).$1, 200);
    });

    test('a stopped server gives no link and forgets its codes', () async {
      final link = server.openLink('boiler', held)!;
      await server.stop();
      expect(server.openLink('boiler', held), isNull);
      expect(server.handoffs.take(codeOf(link)), isNull);
    });

    test('a code is good for a minute; only the newest eight wait', () {
      var now = DateTime.utc(2026, 12, 14);
      final codes = ViewerHandoffs(clock: () => now);
      final first = codes.offer('a');
      expect(first.length, greaterThanOrEqualTo(43));
      now = now.add(viewerHandoffLife);
      expect(codes.take(first), isNull);

      final all = [for (var i = 0; i < 9; i++) codes.offer('$i')];
      expect(all.toSet().length, 9);
      expect(codes.take(all.first), isNull);
      expect(codes.take(all.last), '8');
      expect(codes.take(all.last), isNull);
    });

    test('the link carries the code in its fragment alone', () {
      final link = Uri.parse('http://127.0.0.1:8480/viewer/a#handoff=abc');
      expect(handoffCodeOf(link), 'abc');
      expect(link.query, isEmpty);
      expect(handoffCodeOf(Uri.parse('http://127.0.0.1/viewer/a')), isNull);
      expect(handoffCodeOf(Uri.parse('http://x/viewer/a#handoff=')), isNull);
      expect(handoffCodeOf(Uri.parse('http://x/viewer/a#other')), isNull);
    });
  });

  group('what a caller reaches and how much', () {
    test('only the paths a viewer uses go to the gateway', () async {
      for (final path in ViewerServer.passedPaths) {
        final had = gateway.seen.length;
        expect((await get(path)).$1, isNot(404), reason: path);
        expect(gateway.seen.length, had + 1, reason: path);
        expect(gateway.seen.last.uri.path, path);
      }
      final before = gateway.seen.length;
      for (final path in [
        '/api/users',
        '/api/users/admin',
        '/api/setup',
        '/api/sign-in/methods',
        '/api/devices',
        '/api/sso/x/start',
        '/api/sso/x/callback',
        '/api/login/',
        '/api/me/../users',
        '/api',
      ]) {
        expect((await get(path)).$1, 404, reason: path);
      }
      expect(gateway.seen.length, before, reason: 'none reached the gateway');
    });

    test(
      'a body over the limit is refused, with a length or without',
      () async {
        final big = Uint8List(ViewerServer.maxBody + 1);
        Future<int> post({required bool sized}) async {
          final req = await client.postUrl(at('/api/invoke'));
          if (sized) {
            req.contentLength = big.length;
          }
          req.add(big);
          final resp = await req.close();
          await resp.drain<void>();
          return resp.statusCode;
        }

        expect(await post(sized: true), 413);
        expect(await post(sized: false), 413);
        // a small body goes on
        final ok = await client.postUrl(at('/api/invoke'));
        ok.add(Uint8List(1024));
        expect((await ok.close()).statusCode, 403);
        expect(
          gateway.seen.where((s) => s.body.length > ViewerServer.maxBody),
          isEmpty,
        );
      },
    );

    test('every answer forbids framing and type guessing', () async {
      for (final path in ['/viewer/x', '/api/me', '/nothing']) {
        final (_, _, headers) = await get(path);
        expect(
          headers.value('x-content-type-options'),
          'nosniff',
          reason: path,
        );
        expect(headers.value('x-frame-options'), 'DENY', reason: path);
        expect(
          headers.value('content-security-policy'),
          "frame-ancestors 'none'",
          reason: path,
        );
      }
    });
  });
}
