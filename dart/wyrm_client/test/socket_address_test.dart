// The WebSocket of a gateway whose URL names no port goes to the scheme's
// own port and origin: Studio's client looks its Access token up by the URL
// it is asked to open.
import 'dart:io';

import 'package:test/test.dart';
import 'package:wyrm_client/wyrm_client.dart';

/// Notes the origin of every URL it opens.
class _Noting implements HttpClient {
  _Noting(this._http);

  final HttpClient _http;
  final asked = <String>[];

  @override
  Future<HttpClientRequest> openUrl(String method, Uri url) {
    asked.add(url.origin);
    return _http.openUrl(method, url);
  }

  @override
  void close({bool force = false}) => _http.close(force: force);

  @override
  Object? noSuchMethod(Invocation i) => super.noSuchMethod(i);
}

void main() {
  test('the socket asks the origin of the gateway', () async {
    final server = await HttpServer.bind(InternetAddress.loopbackIPv4, 0);
    addTearDown(() => server.close(force: true));
    server.listen((req) async {
      await req.drain<void>();
      if (WebSocketTransformer.isUpgradeRequest(req)) {
        await WebSocketTransformer.upgrade(req);
        return;
      }
      req.response
        ..headers.contentType = ContentType('application', 'cbor')
        ..add(VMap(const {'session': VStr('s1'), 'exp': VInt(9), 'ticket': VStr('t')}).toCbor());
      await req.response.close();
    });
    final http = _Noting(
      HttpClient()
        ..connectionFactory =
            (_, _, _) => Socket.startConnect(server.address, server.port),
    );
    final gw = await WyrmGateway.login(
      Uri.parse('http://plant.example.com'),
      user: 'olena',
      password: 'pw',
      http: http,
    );
    addTearDown(gw.dispose);
    await gw.connect();
    expect(http.asked, hasLength(3));
    expect(http.asked.toSet(), {'http://plant.example.com'});
  });
}
