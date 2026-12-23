import 'dart:convert';

import 'package:wyrm_client/wyrm_client.dart' show platformNet;

/// Where the viewer's page asks for the record of its server.
const viewerServerPath = '/viewer/api/server';

/// The page a company sign-in ends on (ADR 0078): the gateway sends the
/// browser there with the attempt and its one-time code.
const viewerSsoPath = '/viewer/sso';

/// The answer of [viewerServerPath] for the record [id].
String viewerServerText(String id) => jsonEncode({'id': id});

/// The id of the gateway's record of the viewer server at [base], or null:
/// it has none, or the browser is on a name the gateway does not send
/// anyone back to.
Future<String?> fetchViewerServer(Uri base) async {
  final net = platformNet(null);
  try {
    final reply = await net.send('GET', base.resolve(viewerServerPath));
    return reply.status != 200
        ? null
        : switch (jsonDecode(utf8.decode(reply.body))) {
            {'id': final String id} when id.isNotEmpty => id,
            _ => null,
          };
  } on Object {
    return null;
  } finally {
    net.close();
  }
}
