import 'package:material_ui/material_ui.dart';
import 'package:ui/containers/access_request_card.dart';
import 'package:ui/containers/sign_in_admin.dart';
import 'package:ui/containers/sign_in_test_card.dart';
import 'package:ui/pages/access_page.dart';

// The data of the boards *SignInMethods*, *SignInLdap*, *SignInLocal* and
// *SignInRequests* (design canvas, company-signin.md §2), as the typed
// values Access › Sign-in words.

/// The boards of Access › Sign-in.
enum SignInAdminFrame { methods, ldap, local, requests }

/// What a frame's controls asked for, for a test that presses them.
final class SignInAdminTaps {
  final picks = <SignInPick>[];
}

final _secretAt = DateTime(2026, 12, 3, 12);

final _entra = OidcMethodVm(
  id: 'entra',
  label: 'Entra ID',
  issuer: 'https://login.microsoftonline.com/9f2c/v2.0',
  clientId: '5b1e-studio-plant',
  secretSet: true,
  secretAt: _secretAt,
  redirectUri: 'https://plant.example:8445/api/sso/entra/callback',
  scopes: const ['openid', 'profile', 'email'],
  nameClaim: 'preferred_username',
  groupsClaim: 'groups',
  recheckH: 4,
  reauthDays: 30,
  discoveredAt: DateTime(2026, 12, 7, 9, 31),
  keys: 3,
  roleMap: const [
    RoleMapVm('OT-Engineers', 'engineer'),
    RoleMapVm('OT-Operators-Lviv', 'operator'),
    RoleMapVm('OT-Admins', 'admin'),
  ],
);

LdapMethodVm _corp({bool enabled = true}) => LdapMethodVm(
  id: 'corp',
  enabled: enabled,
  label: 'CORP',
  urls: const ['ldaps://dc1.corp.example', 'ldaps://dc2.corp.example'],
  caSet: true,
  bindDn: 'cn=wyrm-plant,ou=service,dc=corp,dc=example',
  userBase: 'ou=people,dc=corp,dc=example',
  secretSet: true,
  secretAt: _secretAt,
  timeoutS: 5,
  reauthDays: 30,
  roleMap: const [
    RoleMapVm('Maintenance', 'operator'),
    RoleMapVm('OT-Engineers', 'engineer'),
  ],
);

const _oidcTest = SignInTestCardVm(
  browser: true,
  steps: [
    SignInTestStepVm(
      kind: SignInTestStepKind.discovery,
      name: 'discovery',
      state: SignInTestStepState.ok,
      ms: 212,
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.keys,
      name: 'keys',
      state: SignInTestStepState.ok,
      ms: 96,
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.redirectUri,
      name: 'redirect_uri',
      state: SignInTestStepState.ok,
      ms: 1,
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.clientSecret,
      name: 'client_secret',
      state: SignInTestStepState.pending,
    ),
  ],
);

const _ldapTest = SignInTestCardVm(
  steps: [
    SignInTestStepVm(
      kind: SignInTestStepKind.connect,
      name: 'connect',
      state: SignInTestStepState.ok,
      ms: 18,
      detail: 'dc1.corp.example',
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.bind,
      name: 'bind',
      state: SignInTestStepState.ok,
      ms: 6,
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.find,
      name: 'find',
      state: SignInTestStepState.ok,
      ms: 4,
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.groups,
      name: 'groups',
      state: SignInTestStepState.ok,
      ms: 9,
    ),
  ],
  found: SignInTestFoundVm(
    name: 'olena.k',
    roles: ['engineer'],
    groups: ['OT-Engineers', 'All-Staff'],
  ),
);

/// A directory that does not resolve groups in groups (OpenLDAP with
/// nested groups on): the groups were read directly, with a warning, and
/// the person's groups are DNs, shown by their first part.
const _ldapWarnTest = SignInTestCardVm(
  steps: [
    SignInTestStepVm(
      kind: SignInTestStepKind.connect,
      name: 'connect',
      state: SignInTestStepState.ok,
      ms: 18,
      detail: 'ldap.corp.example',
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.bind,
      name: 'bind',
      state: SignInTestStepState.ok,
      ms: 6,
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.find,
      name: 'find',
      state: SignInTestStepState.ok,
      ms: 4,
    ),
    SignInTestStepVm(
      kind: SignInTestStepKind.groups,
      name: 'groups',
      state: SignInTestStepState.warning,
      ms: 9,
      detail:
          '2 groups read directly: the directory does not resolve groups in '
          'groups (not Active Directory); turn nested groups off',
    ),
  ],
  found: SignInTestFoundVm(
    name: 'olena.k',
    roles: ['engineer'],
    groups: [
      'cn=OT-Engineers,ou=Groups,dc=corp,dc=example',
      'cn=All-Staff,ou=Groups,dc=corp,dc=example',
    ],
  ),
);

/// The requests of board *SignInRequests*; [answered] folds the first.
List<AccessRequestVm> signInRequests({bool answered = false}) => [
  AccessRequestVm(
    id: 'r1',
    user: 'olena.k@corp.example',
    stage: answered ? AccessRequestStage.given : AccessRequestStage.open,
    source: 'Entra ID',
    groups: const ['All-Staff', 'OT-Viewers-Lviv'],
    message: 'Commissioning line 2 this week with Taras.',
    answeredBy: answered ? 'admin' : '',
    role: answered ? 'operator' : '',
  ),
  const AccessRequestVm(
    id: 'r2',
    user: 's.petrenko',
    stage: AccessRequestStage.open,
    source: 'CORP',
    groups: ['All-Staff', 'Maintenance'],
    message:
        'I service the boilers on Thursdays and need to read their '
        'alarms.',
  ),
];

final _person = CheckedPersonVm(
  name: 'olena.k',
  local: false,
  source: 'Entra ID',
  groups: const ['OT-Engineers', 'All-Staff'],
  groupRoles: const ['engineer'],
  byHand: [
    HandRoleVm(role: 'operator-line2', by: 'admin', at: _secretAt),
  ],
  roles: const ['engineer', 'operator-line2'],
  devices: 1,
);

/// Access › Sign-in as [frame] holds it.
SignInAdminVm signInAdminData(
  SignInAdminFrame frame, {
  bool directory = true,
  bool answered = false,
  bool busy = false,
  bool locked = false,
  bool corpOff = false,
  bool ldapWarn = false,
}) => SignInAdminVm(
  site: 'plant',
  methods: [
    _entra,
    if (directory) _corp(enabled: !corpOff),
  ],
  picked: switch (frame) {
    .methods => 'entra',
    .ldap => 'corp',
    .local || .requests => null,
  },
  test: switch (frame) {
    .methods => _oidcTest,
    .ldap => ldapWarn ? _ldapWarnTest : _ldapTest,
    .local || .requests => null,
  },
  testOf: switch (frame) {
    .methods => 'Entra ID',
    .ldap => 'CORP',
    .local || .requests => '',
  },
  local: frame == .local ? .adminsOnly : .everyone,
  requests: frame == .local ? const [] : signInRequests(answered: answered),
  roles: const ['admin', 'engineer', 'operator', 'viewer'],
  sysRoles: const ['admin'],
  person: frame == .methods ? _person : null,
  busy: busy,
  locked: locked,
);

/// Access on its Sign-in tab, as [frame] holds it.
Widget signInAdmin(
  SignInAdminFrame frame, {
  SignInAdminTaps? taps,
  bool directory = true,
  bool answered = false,
  bool busy = false,
  bool locked = false,
  bool corpOff = false,
  bool ldapWarn = false,
}) => AccessPage(
  vm: AccessVm(
    site: 'plant',
    tab: AccessView.signIn,
    users: const [
      UserRowVm(name: 'admin', roles: ['admin'], devices: 1),
      UserRowVm(name: 'break-glass', roles: ['admin']),
    ],
    usersLocked: locked,
    signIn: signInAdminData(
      frame,
      directory: directory,
      answered: answered,
      busy: busy,
      locked: locked,
      corpOff: corpOff,
      ldapWarn: ldapWarn,
    ),
  ),
  onTab: (_) {},
  onUser: (_) {},
  onAddUser: () {},
  onAddGrant: () {},
  onPick: (_) {},
  onSignIn: (p) => taps?.picks.add(p),
);
