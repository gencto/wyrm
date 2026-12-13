import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/grant.dart';
import 'package:models/notice_kind.dart';
import 'package:models/studio_notice.dart';
import 'package:wyrm_client/wyrm_client.dart' show GatewayIdentity;

import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/site_state.dart';
import 'reload_shown_action.dart';

/// One document of the gateway's `me` stream (ADR 0062): the grants, `max`,
/// the reach, the admin flag and the roles as the gateway finds them now.
///
/// When they are as they were (the first document repeats the log-in's),
/// nothing changes (`null`). Else the new rights and a notice that they
/// changed go into the state in one step; then the keys refused under the
/// old grants are asked again and the shown screens read again under the
/// new ones. The rail follows the state; a workspace that left it is left
/// for Explorer by the shell.
class ApplyIdentityAction extends Action {
  ApplyIdentityAction(this.me);

  final GatewayIdentity me;

  @override
  Future<AppState?> reduce() async {
    final next = rightsOf(state.site, me);
    if (next == null) {
      return null;
    }
    // the new rights first: every read below is asked under them
    dispatchSync(_SetRights(next));
    deps.liveValues.forgetRefusals();
    deps.liveLists.forgetRefusals();
    await dispatchAndWait(ReloadShownAction());
    return null;
  }
}

/// [site] with the rights of [me], or null when they are the same.
SiteState? rightsOf(SiteState site, GatewayIdentity me) {
  final grants = [for (final g in me.grants) Grant(key: g.k, level: g.p)];
  final role = me.roles.isEmpty ? me.max.wire : me.roles.join(', ');
  if (site.max == me.max &&
      site.reach == me.reach &&
      site.admin == me.admin &&
      site.role == role &&
      site.grants.length == grants.length &&
      site.grants.indexed.every((e) => grants[e.$1] == e.$2)) {
    return null;
  }
  return site.copyWith(
    max: me.max,
    grants: grants.lock,
    reach: me.reach,
    admin: me.admin,
    role: role,
    groups: me.groups.lock,
    groupRoles: me.groupRoles.lock,
    handRoles: me.byHand.lock,
  );
}

/// The new rights and the notice, in one state.
class _SetRights extends Action {
  _SetRights(this.next);

  final SiteState next;

  @override
  AppState reduce() => state.copyWith(
    site: next,
    problems: state.problems.copyWith(
      notices: state.problems.notices.add(
        StudioNotice(id: nextErrorId(), kind: NoticeKind.rightsChanged),
      ),
    ),
  );
}
