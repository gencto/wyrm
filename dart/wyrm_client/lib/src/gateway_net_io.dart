// The gateway client's network over `dart:io` (`gateway_net.dart`).

import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:wyrm_core/wyrm_core.dart';

import 'frames.dart';
import 'gateway_net.dart';

/// The network of this platform; [http] is a `dart:io` `HttpClient` with a
/// `SecurityContext` of the caller's (a private CA for the gateway's
/// certificate), or null for a new one.
GatewayNet platformNet(Object? http) =>
    IoNet(http is HttpClient ? http : HttpClient());

/// [GatewayNet] over a `dart:io` [HttpClient].
final class IoNet implements GatewayNet {
  IoNet(this._http);

  final HttpClient _http;

  @override
  Future<NetReply> send(
    String method,
    Uri url, {
    String? bearer,
    Uint8List? body,
  }) async {
    final req = await _http.openUrl(method, url);
    if (bearer != null) {
      req.headers.set(HttpHeaders.authorizationHeader, 'Bearer $bearer');
    }
    if (body != null) {
      req.headers.contentType = ContentType('application', 'cbor');
      req.contentLength = body.length;
      req.add(body);
    }
    final resp = await req.close();
    final b = BytesBuilder(copy: false);
    await for (final chunk in resp) {
      b.add(chunk);
    }
    return NetReply(resp.statusCode, b.takeBytes());
  }

  @override
  Future<FrameTransport> socket(Uri url) async => WebSocketTransport(
    await WebSocket.connect(url.toString(), customClient: _http),
  );

  @override
  void close() => _http.close();
}

/// [FrameTransport] over a `dart:io` WebSocket (binary CBOR frames).
class WebSocketTransport implements FrameTransport {
  final WebSocket _ws;
  late final Stream<Value> _in;

  WebSocketTransport(this._ws) {
    _in = _ws
        .expand<Value>(
          (Object? m) => m is List<int> ? [decodeFrame(m)] : const [],
        )
        .handleError((Object _) {}, test: (e) => e is CborError)
        .asBroadcastStream();
  }

  @override
  Stream<Value> get incoming => _in;

  @override
  void send(FrameRequest frame) => _ws.add(encodeFrame(frame));

  @override
  Future<void> close() => _ws.close();

  /// Close code from the server (`4001` = session expired or revoked).
  int? get closeCode => _ws.closeCode;
}
