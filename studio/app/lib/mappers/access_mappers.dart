import 'package:business/redux/selectors.dart';
import 'package:business/wyrm/device_keys.dart';
import 'package:models/access_tab.dart';
import 'package:models/audit_line.dart';
import 'package:models/grant_level.dart';
import 'package:models/grant_source.dart';
import 'package:models/role_grant.dart';
import 'package:models/user_info.dart';
import 'package:ui/pages/access_page.dart';
import 'package:wyrm_client/wyrm_client.dart' show GatewayDeviceState, Perm;

import 'device_mappers.dart';
import 'my_access_mappers.dart';
import 'rights_mappers.dart';
import 'sign_in_admin_mappers.dart';

/// A tab of Access as its bar draws it.
extension AccessTabView on AccessTab {
  AccessView get view => switch (this) {
    AccessTab.users => .users,
    AccessTab.signIn => .signIn,
    AccessTab.grants => .grants,
    AccessTab.audit => .audit,
  };
}

/// A tab of Access's bar as the tab it opens.
extension AccessViewTab on AccessView {
  AccessTab get tab => switch (this) {
    AccessView.users => .users,
    AccessView.signIn => .signIn,
    AccessView.grants => .grants,
    AccessView.audit => .audit,
  };
}

extension GrantSourceFrom on GrantSource {
  GrantFrom get from => switch (this) {
    GrantSource.acl => .acl,
    GrantSource.gateway => .gateway,
    GrantSource.link => .link,
  };
}

extension UserInfoRow on UserInfo {
  UserRowVm get row => UserRowVm(
    name: name,
    roles: roles.unlock,
    devices: devices,
    disabled: disabled,
    // a method that was removed is named by its id
    source: company == null ? null : (companyLabel ?? company),
  );
}

/// The level of a grant of `get_permissions` as Access's table says it.
extension GrantLevelUi on GrantLevel {
  GrantLevelVm get ui => switch (this) {
    GrantLevelPerm(:final perm) => GrantAccess(perm.access),
    GrantLevelRule(:final text) => GrantRule(text),
  };
}

extension RoleGrantRow on RoleGrant {
  GrantRowVm get row => GrantRowVm(
    subject: subject,
    path: path,
    level: level.ui,
    from: source.from,
  );
}

extension AuditLineRow on AuditLine {
  AuditRowVm get row =>
      AuditRowVm(time: time, who: who, what: what, result: result);
}

/// A device of a user as Access's inspector draws it.
extension DeviceRowAccess on DeviceRow {
  UserDeviceVm get accessRow => UserDeviceVm(
    id: device.id,
    name: device.name,
    os: device.platform.os,
    removed: device.state == GatewayDeviceState.removed,
    removedBy: removedBy,
    lastUsed: lastUsed,
    added: added,
  );
}

/// What Access draws from the state behind [s], with what is in flight:
/// its tabs, the user picked with their grants and devices, and company
/// sign-in.
AccessVm accessVmOf(Selectors s) {
  final lacks = s.site.lacks(Perm.config, '${s.site.home}/sys');
  final u = s.access.pickedUser;
  return AccessVm(
    site: s.site.name ?? '',
    tab: s.access.tab.view,
    users: [for (final x in s.access.users) x.row],
    grants: [for (final g in s.access.grants) g.row],
    audit: [for (final l in s.access.audit) l.row],
    picked: u == null
        ? null
        : PickedUserVm(
            user: u.row,
            grants: [for (final g in s.access.grantsOf(u)) g.row],
            devices: [
              for (final r in s.device.userRowsAt(u.name, s.clock.now))
                r.accessRow,
            ],
          ),
    usersLocked: lacks != null,
    grantsDisabled: lacks?.disabled,
    signIn: signInAdminVmOf(s, locked: lacks != null),
    // a session that is no admin sees what its roles reach (ADR 0062)
    mine: s.site.isAdmin ? null : myAccessVmOf(s),
  );
}
