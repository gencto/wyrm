// One gateway at two addresses, proven by a session (ADR 0080, amendment
// 2026-12-27), over real connections.
import 'dart:async';
import 'dart:io';

import 'package:business/wyrm/session.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wyrm_client/wyrm_client.dart';

/// A gateway that knows the session `good` as [who]; its other address is
/// [tunnel]. With [away] it sends every caller there instead.
final class _Gateway {
  _Gateway({
    this.who = 'user:olena',
    this.knows = 'good',
    this.ca = 'c0de',
    this.away,
  });

  final String who;
  final String knows;
  final String? ca;
  final String? away;
  String? tunnel;
  late final HttpServer server;

  /// The `Authorization` headers that came to `/api/me`.
  final bearers = <String?>[];

  String get origin => 'http://127.0.0.1:${server.port}';
  GatewayAddress get address => gatewayOf(origin)!;

  Future<void> start() async {
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => server.close(force: true));
    server.listen((r) => unawaited(_serve(r)));
  }

  Future<void> _serve(HttpRequest r) async {
    if (r.uri.path == '/api/ws') {
      (await WebSocketTransformer.upgrade(r)).listen((_) {});
      return;
    }
    await r.drain<void>();
    final bearer = r.headers.value('authorization');
    final out = r.response
      ..headers.contentType = ContentType('application', 'cbor');
    if (r.uri.path == '/api/me') {
      bearers.add(bearer);
    }
    if (away case final to?) {
      out
        ..statusCode = HttpStatus.found
        ..headers.set('location', '$to${r.uri.path}');
    } else if (bearer != 'Bearer $knows') {
      out.statusCode = HttpStatus.unauthorized;
    } else if (r.uri.path == '/api/me') {
      out.add(
        VMap({
          'sub': VStr(who),
          'roles': const VArray([]),
          'grants': const VArray([]),
          'max': const VStr('read'),
          'exp': const VInt(4102444800),
          'site': const VStr('plant'),
          if (tunnel case final t?) 'tunnel': VStr(t),
          if (ca case final c?) 'ca_fp': VStr(c),
        }).toCbor(),
      );
    } else {
      out.add(const VMap({'ticket': VStr('t')}).toCbor());
    }
    await out.close();
  }
}

void main() {
  setUp(() => HttpOverrides.global = null);

  /// What a session on a gateway that names [other] proves of it.
  Future<bool> proven(_Gateway other, {String? named}) async {
    final main = _Gateway();
    await main.start();
    main.tunnel = other.origin;
    other.tunnel = named ?? other.origin;
    const login = GatewayLogin();
    final session = await login.resume(
      GatewayHandoff(
        base: main.address,
        held: const GatewaySession(session: 'good', exp: 4102444800),
      ),
    );
    addTearDown(session.close);
    return login.isSameGateway(
      session,
      await session.identity(),
      other.address,
      ca: 'c0de',
    );
  }

  test('the same gateway knows the session', () async {
    final other = _Gateway();
    await other.start();
    expect(await proven(other), isTrue);
  });

  test('another gateway does not, whatever it is called', () async {
    for (final other in [
      _Gateway(knows: 'another'),
      _Gateway(who: 'user:bohdan'),
      // the main address passed on a session it opened here itself
      _Gateway(ca: 'beef'),
      _Gateway(ca: null),
    ]) {
      await other.start();
      expect(await proven(other), isFalse);
    }
    final elsewhere = _Gateway();
    await elsewhere.start();
    expect(await proven(elsewhere, named: 'https://b.example.com'), isFalse);
  });

  test('a page that sends its caller on never gets the session', () async {
    final target = _Gateway();
    await target.start();
    final page = _Gateway(away: target.origin);
    await page.start();
    expect(await proven(page), isFalse);
    expect(page.bearers, [null]);
    expect(target.bearers, isEmpty);
  });
}
