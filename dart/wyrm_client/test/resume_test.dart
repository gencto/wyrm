// A second engine of the same app carries on the session the first one
// logged in (a Studio preview window): `held` there, `resume` here, and
// the bearer goes out on every request.
import 'dart:io';

import 'package:test/test.dart';
import 'package:wyrm_client/wyrm_client.dart';

void main() {
  late HttpServer server;
  final bearers = <String?>[];

  setUp(() async {
    bearers.clear();
    server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    server.listen((req) async {
      await req.drain<void>();
      bearers.add(req.headers.value(HttpHeaders.authorizationHeader));
      req.response
        ..statusCode = 200
        ..headers.contentType = ContentType('application', 'cbor')
        ..add(VMap(const {'session': VStr('s1'), 'exp': VInt(9)}).toCbor());
      await req.response.close();
    });
  });

  tearDown(() => server.close(force: true));

  test('a resumed gateway sends the held session', () async {
    final base = Uri.parse('http://127.0.0.1:${server.port}');
    final first = await WyrmGateway.login(base, user: 'olena', password: 'pw');
    final held = first.held;
    expect(held.exp, 9);
    expect(held.toString(), isNot(contains('s1')));

    final second = WyrmGateway.resume(base, held);
    expect(second.base, base);
    expect(second.expires, 9);
    // the reply is no identity; only the request's bearer is looked at
    await second.identity().then((_) {}, onError: (Object _) {});
    expect(bearers.last, 'Bearer s1');
    first.dispose();
    second.dispose();
  });
}
