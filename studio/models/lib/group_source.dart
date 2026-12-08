import 'package:wyrm_core/wyrm_core.dart';

/// The kind of sign-in method a company account's groups came from
/// (`source_kind` of `/api/me`, the gateway's `MethodKind`, ADR 0060). It
/// decides how a group a person names matches one the account carries, as
/// the gateway's role map matches it.
enum GroupSource implements WireName {
  /// OpenID Connect: a value of the groups claim, matched as it is.
  oidc('oidc'),

  /// LDAP: a group's DN, matched by the DN in any case or by its first RDN
  /// value in any case.
  ldap('ldap');

  const GroupSource(this.wire);

  @override
  final String wire;

  static GroupSource? fromWire(String wire) =>
      values.where((s) => s.wire == wire).firstOrNull;
}
