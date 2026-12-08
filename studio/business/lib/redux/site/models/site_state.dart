import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/grant.dart';
import 'package:models/site_choice.dart';
import 'package:wyrm_client/wyrm_client.dart' show HandRole, Perm;

import '../../../wyrm/session.dart';

part 'site_state.freezed.dart';

@freezed
abstract class SiteState with _$SiteState {
  const factory SiteState({
    GatewayAddress? gateway,
    String? user,
    String? name,
    String? role,
    @Default(false) bool connected,
    String? current,
    @Default(IListConst([])) IList<Grant> grants,
    @Default(IListConst([])) IList<SiteChoice> choices,

    /// The highest level the session may use (`/api/me` `max`), set with
    /// [grants] at log-in; null while `/api/me` is not read, and then no
    /// grant gives any right (the cap is closed).
    Perm? max,

    /// Where the roles of a company account come from (`/api/me`, ADR 0060
    /// §3.2): the method as it is named (null for a local account), the
    /// groups it sent, the roles they gave and the roles given by hand.
    String? source,
    @Default(IListConst([])) IList<String> groups,
    @Default(IListConst([])) IList<String> groupRoles,
    @Default(IListConst([])) IList<HandRole> handRoles,
  }) = _SiteState;
}
