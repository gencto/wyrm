import 'dart:convert';

import 'package:wyrm_client/wyrm_client.dart' show viewerRequestMessage;

import 'viewer_tls.dart';

/// The two headers by which a viewer server the gateway knows says whose
/// request it passes on (ADR 0078). The browser's own are never passed.
const viewerServerHeader = 'wyrm-viewer';
const viewerClientHeader = 'wyrm-client';

/// This Studio as its gateway knows it: the record's facts its web server
/// needs, and the key that signs for it.
final class KnownViewer {
  const KnownViewer({
    required this.id,
    required this.site,
    required this.names,
    required this.port,
    required this._key,
    this._clock = DateTime.now,
  });

  final String id;
  final String site;

  /// The names and addresses browsers may come back to after a company
  /// sign-in, and the port.
  final List<String> names;
  final int port;
  final ViewerKey _key;
  final DateTime Function() _clock;

  /// The headers of one request passed on for the browser at [address]:
  /// [method] and [target] (path and query) as the gateway gets them. The
  /// signature says whose address it is and gives no right.
  Map<String, String> headers({
    required String address,
    required String method,
    required String target,
  }) {
    // an IPv6 address may carry the zone of this computer's interface
    final client = address.split('%').first;
    final time = _clock().millisecondsSinceEpoch ~/ 1000;
    final signature = base64Url
        .encode(
          ecdsaSha256(
            _key.private,
            viewerRequestMessage(
              site: site,
              id: id,
              time: time,
              address: client,
              method: method,
              target: target,
            ),
          ),
        )
        .replaceAll('=', '');
    return {
      viewerServerHeader: '$id.$time.$signature',
      viewerClientHeader: client,
    };
  }
}
