import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'view_share_fault.dart';
import 'viewer_record.dart';

part 'view_share.freezed.dart';

/// Studio's sharing of its published views in a browser (ADR 0057): the
/// setting, and what the server does now.
@freezed
abstract class ViewShare with _$ViewShare {
  const factory ViewShare({
    /// *Share views* is on (kept in Studio's settings).
    @Default(false) bool on,

    /// The port the server listens on (loopback); null while it does not:
    /// the setting is off, nobody is logged in, or [fault].
    int? port,

    /// Why it does not listen though [on] and somebody is logged in.
    ViewShareFault? fault,

    /// *Open to the network* is on (kept in Studio's settings): other
    /// computers may open the views, over HTTPS; off: this computer only.
    @Default(false) bool network,

    /// The port the server is to listen on (kept in Studio's settings).
    @Default(ViewShare.defaultPort) int portSetting,

    /// The address of this computer other computers reach it at, while
    /// the server listens for them; null: this computer only.
    String? host,

    /// SHA-256 of the certificate the server presents to other computers
    /// (`AB:CD:…`); null while it serves this computer only.
    String? fingerprint,

    /// The server presents the certificate of the site's CA (ADR 0078),
    /// not Studio's own; [fingerprint] is null then.
    @Default(false) bool certified,

    /// The gateway in use registers viewer servers (`/api/info`).
    @Default(false) bool offered,

    /// This Studio's record at that gateway.
    ViewerRecord? record,

    /// The names a registration proposes: this computer's addresses, then
    /// its name.
    @Default(IListConst([])) IList<String> proposed,
  }) = _ViewShare;

  const ViewShare._();

  /// The port the server listens on unless a person picked another.
  static const defaultPort = 8480;

  /// A port a person may pick: those below 1024 are the system's, which
  /// lets no ordinary program listen there.
  static bool portAllowed(int port) => port >= 1024 && port <= 65535;

  /// Where the views are served now; null while they are not.
  String? get address => switch ((port, host)) {
    (final p?, final h?) => 'https://$h:$p',
    (final p?, null) => 'http://127.0.0.1:$p',
    _ => null,
  };

  /// The address of the published project [id] while the server listens.
  String? linkOf(String id) => switch (address) {
    final a? => '$a/viewer/${Uri.encodeComponent(id)}',
    null => null,
  };
}
