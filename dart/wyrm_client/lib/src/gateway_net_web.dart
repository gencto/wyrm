// The gateway client's network in a browser (`gateway_net.dart`): `fetch`
// and the browser's `WebSocket` (`package:web`).
//
// A browser sends these requests only to its own origin unless the gateway
// answers with CORS headers (it sends none), so the page must be served
// from the gateway's origin or through a reverse proxy in front of both
// (ADR 0057: Studio's own server). There is no `HttpClient` here: the
// browser's certificate store decides which gateway certificate is
// trusted.

import 'dart:async';
import 'dart:js_interop';
import 'dart:typed_data';

import 'package:web/web.dart' as web;
import 'package:wyrm_core/wyrm_core.dart';

import 'api.dart';
import 'frames.dart';
import 'gateway_net.dart';

/// The network of this platform. [http] is not used in a browser.
GatewayNet platformNet(Object? http) => const BrowserNet();

/// [GatewayNet] over the browser's `fetch` and `WebSocket`.
final class BrowserNet implements GatewayNet {
  const BrowserNet();

  @override
  Future<NetReply> send(
    String method,
    Uri url, {
    String? bearer,
    Uint8List? body,
  }) async {
    final headers = web.Headers();
    if (body != null) {
      headers.append('content-type', 'application/cbor');
    }
    if (bearer != null) {
      headers.append('authorization', 'Bearer $bearer');
    }
    final web.Response resp;
    try {
      resp = await web.window
          .fetch(
            url.toString().toJS,
            web.RequestInit(
              method: method,
              headers: headers,
              // a GET or a DELETE carries no body, an empty POST does
              body: body == null || (body.isEmpty && method != 'POST')
                  ? null
                  : body.toJS,
            ),
          )
          .toDart;
    } catch (e) {
      // A refused connection and a response blocked by CORS look the same
      // to a page: `TypeError: Failed to fetch`.
      throw WyrmException.of(Status.disconnected, 'no answer from $url: $e');
    }
    return NetReply(
      resp.status,
      (await resp.arrayBuffer().toDart).toDart.asUint8List(),
    );
  }

  @override
  Future<FrameTransport> socket(Uri url) => WebSocketTransport.connect(url);

  @override
  void close() {}
}

/// [FrameTransport] over the browser's WebSocket (binary CBOR frames).
class WebSocketTransport implements FrameTransport {
  final web.WebSocket _ws;
  final _in = StreamController<Value>.broadcast();
  int? _closeCode;

  WebSocketTransport._(this._ws) {
    _ws.addEventListener(
      'message',
      ((web.MessageEvent e) {
        final data = e.data;
        if (data.isA<JSArrayBuffer>()) {
          try {
            _in.add(decodeFrame((data! as JSArrayBuffer).toDart.asUint8List()));
          } on CborError {
            // not a frame: dropped, as on the `dart:io` transport
          }
        }
      }).toJS,
    );
    _ws.addEventListener(
      'close',
      ((web.CloseEvent e) {
        _closeCode = e.code;
        _in.close();
      }).toJS,
    );
  }

  /// Opens [url] (`ws://` or `wss://`); fails with `disconnected` when the
  /// socket closes before it opened.
  static Future<WebSocketTransport> connect(Uri url) {
    final ws = web.WebSocket(url.toString())..binaryType = 'arraybuffer';
    final t = WebSocketTransport._(ws);
    final opened = Completer<WebSocketTransport>();
    ws.addEventListener(
      'open',
      ((web.Event _) {
        if (!opened.isCompleted) opened.complete(t);
      }).toJS,
    );
    void failed(web.Event _) {
      if (!opened.isCompleted) {
        opened.completeError(
          WyrmException.of(Status.disconnected, 'WebSocket did not open: $url'),
        );
      }
    }

    ws.addEventListener('error', failed.toJS);
    ws.addEventListener('close', failed.toJS);
    return opened.future;
  }

  @override
  Stream<Value> get incoming => _in.stream;

  @override
  void send(FrameRequest frame) => _ws.send(encodeFrame(frame).toJS);

  @override
  Future<void> close() async => _ws.close();

  /// Close code from the server (`4001` = session expired or revoked).
  int? get closeCode => _closeCode;
}
