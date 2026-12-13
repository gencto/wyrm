// What the gateway client needs of the platform it runs on: one HTTP
// exchange and a WebSocket of binary frames. `gateway_net_io.dart` gives
// it over `dart:io`, `gateway_net_web.dart` over the browser's `fetch`
// and `WebSocket`; `gateway.dart` is the same on both.

import 'dart:typed_data';

import 'frames.dart';

/// The answer of one HTTP exchange with a gateway.
final class NetReply {
  const NetReply(this.status, this.body);

  /// The HTTP status.
  final int status;
  final Uint8List body;
}

/// The network of a gateway client.
abstract interface class GatewayNet {
  /// One request: [bearer] in `Authorization`, [body] as
  /// `application/cbor` when there is one (an empty one is still a body).
  Future<NetReply> send(
    String method,
    Uri url, {
    String? bearer,
    Uint8List? body,
  });

  /// A WebSocket to [url] (`ws://` or `wss://`).
  Future<FrameTransport> socket(Uri url);

  /// Frees what the exchanges keep open; sockets stay until closed.
  void close();
}
