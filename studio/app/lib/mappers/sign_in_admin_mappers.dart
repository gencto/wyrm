import 'package:business/redux/selectors.dart';
import 'package:ui/containers/access_request_card.dart';
import 'package:ui/containers/sign_in_admin.dart';
import 'package:ui/containers/sign_in_test_card.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'attr_mappers.dart';

// Access › Sign-in (company-signin.md §2) as `ui` draws it: one exhaustive
// switch per enum (studio-rules §3); times leave here as `DateTime`s and
// are worded in `ui`.

DateTime _at(int seconds) =>
    DateTime.fromMillisecondsSinceEpoch(seconds * 1000, isUtc: true).toLocal();

extension LocalModeChoice on LocalMode {
  LocalChoice get choice => switch (this) {
    LocalMode.on => .everyone,
    LocalMode.adminsOnly => .adminsOnly,
    LocalMode.off => .nobody,
  };
}

extension LocalChoiceMode on LocalChoice {
  LocalMode get mode => switch (this) {
    LocalChoice.everyone => .on,
    LocalChoice.adminsOnly => .adminsOnly,
    LocalChoice.nobody => .off,
  };
}

extension LdapTlsUi on LdapTls {
  LdapTlsMode get ui => switch (this) {
    LdapTls.ldaps => .ldaps,
    LdapTls.startTls => .startTls,
    LdapTls.plain => .plain,
  };
}

extension LdapGroupsUi on LdapGroupsBy {
  LdapGroupsMode get ui => switch (this) {
    LdapGroupsBy.memberOf => .memberOf,
    LdapGroupsBy.member => .member,
  };
}

extension SignInMethodRecordUi on SignInMethodRecord {
  List<RoleMapVm> get _map => [
    for (final r in roleMap) RoleMapVm(r.group, r.role),
  ];

  DateTime? get _secretAt => switch (secretAt) {
    final t? => _at(t),
    null => null,
  };

  /// The method as Access › Sign-in draws it.
  CompanyMethodVm get ui => switch (this) {
    final OidcMethodRecord m => OidcMethodVm(
      id: m.id,
      label: m.label,
      fromFile: m.fromFile,
      enabled: m.enabled,
      secretSet: m.secretSet,
      secretAt: _secretAt,
      caSet: m.caPem != null,
      reauthDays: m.reauthDays,
      roleMap: _map,
      attributes: [
        for (final r in m.attributes?.rows ?? const <AttrRow>[]) r.ui,
      ],
      attrFrom: (m.attributes?.from ?? AttrSource.idToken).ui,
      pictureHosts: m.attributes?.pictureHosts ?? const [],
      issuer: m.issuer,
      clientId: m.clientId,
      scopes: m.scopes,
      nameClaim: m.nameClaim,
      groupsClaim: m.groupsClaim,
      recheckH: m.recheckH,
      redirectUri: m.redirectUri,
      discoveredAt: switch (m.discoveredAt) {
        final t? => _at(t),
        null => null,
      },
      keys: m.keys,
    ),
    final LdapMethodRecord m => LdapMethodVm(
      id: m.id,
      label: m.label,
      fromFile: m.fromFile,
      enabled: m.enabled,
      secretSet: m.secretSet,
      secretAt: _secretAt,
      caSet: m.caPem != null,
      reauthDays: m.reauthDays,
      roleMap: _map,
      attributes: [
        for (final r in m.attributes?.rows ?? const <AttrRow>[]) r.ui,
      ],
      urls: m.urls,
      tls: m.tls.ui,
      bindDn: m.bindDn,
      userBase: m.userBase,
      userFilter: m.userFilter,
      groups: m.groups.ui,
      nested: m.nested,
      groupBase: m.groupBase,
      timeoutS: m.timeoutS,
    ),
  };
}

extension on SignInStepKind {
  SignInTestStepKind get ui => switch (this) {
    SignInStepKind.connect => .connect,
    SignInStepKind.bind => .bind,
    SignInStepKind.find => .find,
    SignInStepKind.groups => .groups,
    SignInStepKind.userBind => .userBind,
    SignInStepKind.discovery => .discovery,
    SignInStepKind.keys => .keys,
    SignInStepKind.clientSecret => .clientSecret,
    SignInStepKind.redirectUri => .redirectUri,
  };
}

extension on SignInStepState {
  SignInTestStepState get ui => switch (this) {
    SignInStepState.ok => .ok,
    SignInStepState.failed => .failed,
    SignInStepState.pending => .pending,
    SignInStepState.warning => .warning,
    SignInStepState.skipped => .skipped,
  };
}

extension on AccessRequestState {
  AccessRequestStage get stage => switch (this) {
    AccessRequestState.open => .open,
    AccessRequestState.given => .given,
    AccessRequestState.declined => .declined,
    AccessRequestState.expired => .expired,
  };
}

/// How long a role given to a request lasts; null for no end.
extension GiveForDuration on GiveFor {
  Duration? get lasts => switch (this) {
    GiveFor.day => const Duration(days: 1),
    GiveFor.week => const Duration(days: 7),
    GiveFor.month => const Duration(days: 30),
    GiveFor.noEnd => null,
  };

  /// The end of a role given at [now], in seconds since the epoch.
  int? until(DateTime now) => switch (lasts) {
    final d? => now.add(d).millisecondsSinceEpoch ~/ 1000,
    null => null,
  };
}

extension GatewayUserDetailUi on GatewayUserDetail {
  CheckedPersonVm get ui => CheckedPersonVm(
    name: name,
    local: isLocal,
    source: sourceLabel ?? source,
    disabled: disabled,
    signedIn: switch (signedIn) {
      final t? => _at(t),
      null => null,
    },
    checked: switch (checked) {
      final t? => _at(t),
      null => null,
    },
    groups: groups,
    groupRoles: groupRoles,
    byHand: [
      for (final h in byHand)
        HandRoleVm(
          role: h.role,
          by: h.by,
          at: _at(h.at),
          until: switch (h.until) {
            final t? => _at(t),
            null => null,
          },
        ),
    ],
    roles: roles,
    devices: devices,
    attrs: identityAttrsVmOf(
      attrs,
      attrsState,
      attrsAt,
      from: sourceLabel ?? source,
    ),
  );
}

/// What Access › Sign-in draws from the state behind [s], with what is in
/// flight; [locked] for who is no administrator of the gateway.
SignInAdminVm signInAdminVmOf(Selectors s, {required bool locked}) {
  final a = s.signInAdmin;
  final tested = a.methods.where((m) => m.id == a.testOf).firstOrNull;
  final sso = a.ssoTest;
  final test = a.test;
  return SignInAdminVm(
    site: s.site.name ?? '',
    methods: [for (final m in a.methods) m.ui],
    picked: a.selected,
    test: tested == null || (test == null && sso == null)
        ? null
        : SignInTestCardVm(
            steps: [
              for (final s in test?.steps ?? const <SignInTestStep>[])
                SignInTestStepVm(
                  kind: s.kind?.ui,
                  name: s.name,
                  state: s.state.ui,
                  ms: s.ms,
                  detail: s.detail,
                ),
            ],
            found: switch ((sso, test?.found)) {
              (final s?, _) => SignInTestFoundVm(
                name: s.name,
                roles: s.roles,
                groups: s.groups,
              ),
              (null, final f?) => SignInTestFoundVm(
                name: f.name,
                roles: f.roles,
                groups: f.groups,
              ),
              (null, null) => null,
            },
            browser: tested.kind == SignInKind.oidc,
            busy: s.waiting.testSignInMethod || s.waiting.sso,
            claims: [
              for (final c in sso?.claims ?? const <SsoClaim>[])
                ClaimVm(c.name, c.value),
            ],
            attributes: [
              for (final a
                  in sso?.attributes ??
                      test?.found?.attributes ??
                      const <AttrRead>[])
                a.ui,
            ],
            names: test?.found?.names ?? const [],
          ),
    testOf: tested?.label ?? '',
    local: a.local.choice,
    requests: [
      for (final r in a.requests)
        AccessRequestVm(
          id: r.id,
          user: r.user,
          stage: r.state.stage,
          source:
              a.methods.where((m) => m.id == r.source).firstOrNull?.label ??
              r.source ??
              '',
          groups: r.groups,
          at: _at(r.at),
          message: r.message,
          answeredBy: r.answeredBy ?? '',
          role: r.role ?? '',
          until: switch (r.until) {
            final t? => _at(t),
            null => null,
          },
        ),
    ],
    roles: s.access.roleNames,
    sysRoles: s.access.sysRoles,
    person: a.person?.ui,
    loading: s.waiting.signInMethods && !a.loaded,
    busy:
        s.waiting.saveSignInMethod ||
        s.waiting.setLocalMode ||
        s.waiting.answerAccessRequest ||
        s.waiting.checkPerson ||
        s.waiting.setHandRole ||
        s.waiting.signOutPerson ||
        s.waiting.testSignInMethod ||
        s.waiting.sso,
    locked: locked,
  );
}
