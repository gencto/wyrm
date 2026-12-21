import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/grant.dart';
import 'package:models/live_set.dart';
import 'package:models/site_choice.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show
        $SessionReachCopyWith,
        AttrState,
        HandRole,
        IdentityAttr,
        Perm,
        SessionReach;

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

    /// What the grants reach per section (`/api/me` `reach`, ADR 0062),
    /// as the gateway computes it; null from an older gateway.
    SessionReach? reach,

    /// The gateway's user management answers this user (`/api/me`
    /// `admin`); null from an older gateway.
    bool? admin,

    /// The person's own identity attributes (`/api/me`, ADR 0061), when the
    /// gateway read them (seconds since the epoch), and how they stand.
    /// Held in memory for the session only; they never decide a right.
    @Default(IMapConst({})) IMap<String, IdentityAttr> attrs,
    int? attrsAt,
    @Default(AttrState.none) AttrState attrsState,

    /// What the shell keeps live for the switcher while it is on screen:
    /// the list of the home site's `downstream`, so a broker authorized,
    /// connected or removed there is in the choices without a new login
    /// (`FollowSitesAction`). Null while the shell is not shown.
    LiveSet? follow,

    /// When the gateway socket was lost; null while it is up
    /// (docs/design/specs/offline.md §2, case A).
    DateTime? lostAt,

    /// The sites whose reads failed because their broker could not be
    /// reached while the socket stayed up, and since when (case B by a
    /// failure); a site leaves it when an answer of its own comes.
    @Default(IMapConst({})) IMap<String, DateTime> unreached,

    /// The sites whose tables were filled from the answer cache and not
    /// answered since, and when the cache took them (§3).
    @Default(IMapConst({})) IMap<String, DateTime> cachedAt,

    /// The sign-in method of this session's account, by its id: `/api/me`
    /// `source` (ADR 0060), `local` for a local account. The account's
    /// own, not the button last used on this gateway (`session.lastKind`),
    /// which another person on this computer may have pressed.
    String? method,
  }) = _SiteState;
}
