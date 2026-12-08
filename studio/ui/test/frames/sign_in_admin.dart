import 'dart:convert';
import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';
import 'package:ui/containers/access_request_card.dart';
import 'package:ui/containers/attr_words.dart';
import 'package:ui/containers/identity_attrs.dart';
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

/// A 1 × 1 green PNG: the photo of the frames.
final Uint8List photo = base64Decode(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgG'
  'AWjR9awAAAABJRU5ErkJggg==',
);

/// The attribute rows of the frames' Entra ID (ADR 0061).
const entraAttrs = [
  AttrRowVm(name: 'display_name', from: 'name'),
  AttrRowVm(name: 'email', from: 'email'),
  AttrRowVm(name: 'country', from: 'address', field: 'country'),
  AttrRowVm(name: 'photo', from: 'picture', kind: AttrKind.image),
];

/// The attribute rows of the frames' CORP directory.
const corpAttrs = [
  AttrRowVm(name: 'display_name', from: 'displayName'),
  AttrRowVm(name: 'department', from: 'department'),
  AttrRowVm(name: 'manager', from: 'manager', change: AttrChange.rdn),
  AttrRowVm(name: 'photo', from: 'thumbnailPhoto', kind: AttrKind.image),
];

/// What the gateway holds for olena.k (Check a person, Account › Security).
IdentityAttrsVm olenaAttrs({AttrStanding standing = AttrStanding.fresh}) =>
    IdentityAttrsVm(
      standing: standing,
      from: 'Entra ID',
      readAt: DateTime(2026, 12, 8, 9, 14),
      attrs: [
        const IdentityAttrVm(
          name: 'display_name',
          value: AttrTextVm('Olena Kovalenko'),
        ),
        const IdentityAttrVm(
          name: 'department',
          value: AttrTextVm('Packaging'),
        ),
        const IdentityAttrVm(
          name: 'teams',
          value: AttrListVm(['Line 2', 'Night shift']),
        ),
        const IdentityAttrVm(name: 'email_ok', value: AttrFlagVm(on: true)),
        IdentityAttrVm(name: 'photo', value: AttrImageVm(photo)),
      ],
    );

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

CheckedPersonVm _person({bool attrs = false}) => CheckedPersonVm(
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
  attrs: attrs ? olenaAttrs() : null,
);

/// An OIDC test that signed in: the claims and the mapped attributes.
SignInTestCardVm _oidcAttrsTest() => SignInTestCardVm(
  browser: true,
  steps: _oidcTest.steps,
  found: const SignInTestFoundVm(
    name: 'olena.k',
    roles: ['engineer'],
    groups: ['OT-Engineers'],
  ),
  claims: const [
    ClaimVm('name', 'Olena Kovalenko'),
    ClaimVm('email', 'olena.k@corp.example'),
    ClaimVm('preferred_username', 'olena.k@corp.example'),
  ],
  attributes: const [
    AttrReadVm(
      name: 'display_name',
      from: 'name',
      value: AttrTextVm('Olena Kovalenko'),
    ),
    AttrReadVm(
      name: 'email',
      from: 'email',
      value: AttrTextVm('olena.k@corp.example'),
    ),
    AttrReadVm(
      name: 'country',
      from: 'address',
      trouble: AttrTrouble.missing,
    ),
    AttrReadVm(
      name: 'photo',
      from: 'picture',
      trouble: AttrTrouble.hostNotListed,
    ),
  ],
);

/// An LDAP test: the mapped rows and the names on the entry.
SignInTestCardVm _ldapAttrsTest() => SignInTestCardVm(
  steps: _ldapTest.steps,
  found: _ldapTest.found,
  names: const [
    'cn',
    'department',
    'displayName',
    'mail',
    'manager',
    'memberOf',
    'thumbnailPhoto',
  ],
  attributes: [
    const AttrReadVm(
      name: 'display_name',
      from: 'displayName',
      value: AttrTextVm('Olena Kovalenko'),
    ),
    const AttrReadVm(
      name: 'department',
      from: 'department',
      value: AttrTextVm('Packaging'),
    ),
    const AttrReadVm(
      name: 'manager',
      from: 'manager',
      value: AttrTextVm('Taras Bondar'),
    ),
    AttrReadVm(
      name: 'photo',
      from: 'thumbnailPhoto',
      value: AttrImageVm(photo),
    ),
  ],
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
  bool attrs = false,
}) => SignInAdminVm(
  site: 'plant',
  methods: [
    if (attrs)
      OidcMethodVm(
        id: _entra.id,
        label: _entra.label,
        issuer: _entra.issuer,
        clientId: _entra.clientId,
        secretSet: true,
        secretAt: _secretAt,
        redirectUri: _entra.redirectUri,
        scopes: _entra.scopes,
        nameClaim: _entra.nameClaim,
        groupsClaim: _entra.groupsClaim,
        recheckH: 4,
        reauthDays: 30,
        roleMap: _entra.roleMap,
        attributes: entraAttrs,
        pictureHosts: const ['lh3.googleusercontent.com'],
      )
    else
      _entra,
    if (directory && attrs)
      LdapMethodVm(
        id: 'corp',
        label: 'CORP',
        urls: const ['ldaps://dc1.corp.example'],
        bindDn: 'cn=wyrm-plant,ou=service,dc=corp,dc=example',
        userBase: 'ou=people,dc=corp,dc=example',
        secretSet: true,
        secretAt: _secretAt,
        timeoutS: 5,
        reauthDays: 30,
        attributes: corpAttrs,
      )
    else if (directory)
      _corp(enabled: !corpOff),
  ],
  picked: switch (frame) {
    .methods => 'entra',
    .ldap => 'corp',
    .local || .requests => null,
  },
  test: switch (frame) {
    .methods => attrs ? _oidcAttrsTest() : _oidcTest,
    .ldap =>
      attrs
          ? _ldapAttrsTest()
          : ldapWarn
          ? _ldapWarnTest
          : _ldapTest,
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
  person: frame == .methods ? _person(attrs: attrs) : null,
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
  bool attrs = false,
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
      attrs: attrs,
    ),
  ),
  onTab: (_) {},
  onUser: (_) {},
  onAddUser: () {},
  onAddGrant: () {},
  onPick: (_) {},
  onSignIn: (p) => taps?.picks.add(p),
);
