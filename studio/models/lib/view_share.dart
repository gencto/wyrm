import 'package:freezed_annotation/freezed_annotation.dart';

import 'view_share_fault.dart';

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
  }) = _ViewShare;

  const ViewShare._();

  /// The address of the published project [id] while the server listens.
  String? linkOf(String id) => switch (port) {
    final p? => 'http://127.0.0.1:$p/viewer/${Uri.encodeComponent(id)}',
    null => null,
  };
}
