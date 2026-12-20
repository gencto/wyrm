import 'package:wyrm_core/wyrm_core.dart';

/// The state of one upstream of a platform link, as its `status` leaf
/// names it (ADR 0035, 0074; `docs/uplink.md`).
enum UpstreamState implements WireName {
  connecting('connecting'),
  connected('connected'),

  /// A network error: the link connects again after a back-off.
  waiting('waiting'),

  /// The platform refused the credentials, or a secret is missing:
  /// nothing is tried again until Edit, Set password or Enable.
  failed('failed'),
  disabled('disabled');

  const UpstreamState(this.wire);

  @override
  final String wire;

  static UpstreamState? fromWire(String wire) =>
      values.where((s) => s.wire == wire).firstOrNull;
}
