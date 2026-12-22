// The typed shapes of company sign-in (crates/wyrm-gateway `signin`,
// ADR 0060): the closed sets as enums and each reply as a model with one
// decoder, `fromValue`. A reply that does not have its shape throws a
// `DecodeError` naming the field.
//
// The sources of truth, checked by `test/wire_sources_test.dart`:
// `signin/store.rs` (LocalMode, MethodKind, Icon, LdapTls, GroupsBy),
// `signin.rs` (StepState), `signin/api.rs` (the states of a request, the
// purposes of a start), `http.rs` (the codes of `From<LoginError>`).

import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart';

import 'attr_types.dart';

part 'sign_in_types.freezed.dart';

/// Who may log in with a local account (`store.rs` `LocalMode`), as an
/// administrator reads and sets it. Closed; what `/api/info` tells a log-in
/// page is [LocalAccess].
enum LocalMode implements WireName {
  on('on'),
  adminsOnly('admins_only'),
  off('off');

  @override
  final String wire;
  const LocalMode(this.wire);

  static LocalMode? fromWire(String s) => wireByName(values, s);
}

/// Who may log in with a local account, as `/api/info` `local` tells a
/// log-in page. Open, unlike [LocalMode]: a mode of a newer gateway reads
/// as [unknown], so the page still opens. The gateway enforces its rule
/// whatever the page offers.
enum LocalAccess {
  on,
  adminsOnly,
  off,
  unknown;

  /// The mode named [s]; [unknown] for a name this client does not have.
  static LocalAccess of(String s) => switch (LocalMode.fromWire(s)) {
    final mode? => ofMode(mode),
    null => unknown,
  };

  static LocalAccess ofMode(LocalMode mode) => switch (mode) {
    LocalMode.on => on,
    LocalMode.adminsOnly => adminsOnly,
    LocalMode.off => off,
  };
}

/// The kind of a sign-in method (`store.rs` `MethodKind`). Closed.
enum SignInKind implements WireName {
  oidc('oidc'),
  ldap('ldap');

  @override
  final String wire;
  const SignInKind(this.wire);

  static SignInKind? fromWire(String s) => wireByName(values, s);
}

/// The kind of the method an account comes from (`source_kind` of a user)
/// and of a method a gateway offers (`/api/info` `sign_in[].kind`). Open,
/// unlike [SignInKind]: a newer gateway may name a kind this client does
/// not have, and that reads as [unknown], so the record still decodes and
/// nothing takes it for another kind.
enum SourceKind {
  oidc,
  ldap,
  unknown;

  /// Null for no kind (a local account, a method removed since).
  static SourceKind? fromWire(String? s) => s == null ? null : of(s);

  /// The kind named [s]; [unknown] for a name this client does not have.
  static SourceKind of(String s) => switch (SignInKind.fromWire(s)) {
    SignInKind.oidc => oidc,
    SignInKind.ldap => ldap,
    null => unknown,
  };
}

/// The mark on a method's button (`store.rs` `Icon`). The set grows: a mark
/// this client does not know decodes as [generic].
enum SignInIcon implements WireName {
  microsoft('microsoft'),
  google('google'),
  keycloak('keycloak'),
  generic('generic'),
  directory('directory');

  @override
  final String wire;
  const SignInIcon(this.wire);

  static SignInIcon? fromWire(String s) => wireByName(values, s);
}

/// How an LDAP connection is protected (`store.rs` `LdapTls`). Closed.
enum LdapTls implements WireName {
  ldaps('ldaps'),
  startTls('starttls'),
  plain('plain');

  @override
  final String wire;
  const LdapTls(this.wire);

  static LdapTls? fromWire(String s) => wireByName(values, s);
}

/// Where an LDAP method reads a user's groups (`store.rs` `GroupsBy`).
enum LdapGroupsBy implements WireName {
  memberOf('memberOf'),
  member('member');

  @override
  final String wire;
  const LdapGroupsBy(this.wire);

  static LdapGroupsBy? fromWire(String s) => wireByName(values, s);
}

/// How a step of a test ended (`signin.rs` `StepState`). Closed.
enum SignInStepState implements WireName {
  ok('ok'),
  failed('failed'),

  /// Only a real sign-in proves it.
  pending('pending'),

  /// It answered, but what it found needs a look (no group read).
  warning('warning'),

  /// Not run: the test was not given what it needs (no person named).
  skipped('skipped');

  @override
  final String wire;
  const SignInStepState(this.wire);

  static SignInStepState? fromWire(String s) => wireByName(values, s);
}

/// The steps a test reports (`signin/ldap.rs`, `signin/oidc.rs`). The set
/// grows: a step this client does not know has `kind: null` and keeps its
/// text in `name`.
enum SignInStepKind implements WireName {
  connect('connect'),
  bind('bind'),
  find('find'),
  groups('groups'),
  userBind('user_bind'),
  discovery('discovery'),
  keys('keys'),
  clientSecret('client_secret'),
  redirectUri('redirect_uri');

  @override
  final String wire;
  const SignInStepKind(this.wire);

  static SignInStepKind? fromWire(String s) => wireByName(values, s);
}

/// The state of an access request as an admin sees it
/// (`signin/api.rs` `request_value`). Closed.
enum AccessRequestState implements WireName {
  open('open'),
  given('given'),
  declined('declined'),
  expired('expired');

  @override
  final String wire;
  const AccessRequestState(this.wire);

  static AccessRequestState? fromWire(String s) => wireByName(values, s);
}

/// Where the person who asks stands (`GET /api/access-request` `state`).
/// Closed.
enum AccessAskState implements WireName {
  /// No request, or one too old to count.
  none('none'),
  open('open'),

  /// The account has a role now.
  given('given'),
  declined('declined');

  @override
  final String wire;
  const AccessAskState(this.wire);

  static AccessAskState? fromWire(String s) => wireByName(values, s);
}

/// What a browser sign-in is for (`POST /api/sso/<id>/start` `purpose`).
enum SsoPurpose implements WireName {
  login('login'),

  /// An admin's *Sign in as you to test*.
  test('test'),

  /// A step-up of the caller's session.
  confirm('confirm');

  @override
  final String wire;
  const SsoPurpose(this.wire);
}

/// The `code` of a sign-in refusal (`http.rs` `From<LoginError>`, and
/// `no_role` of `has_role`). The set grows: [signInRefusalOf] is null for a
/// code this client does not know.
enum SignInRefusal implements WireName {
  localNotAllowed('local_not_allowed'),
  directoryUnreachable('directory_unreachable'),
  idpUnreachable('idp_unreachable'),
  accountDisabled('account_disabled'),
  nameClash('name_clash'),
  ssoCancelled('sso_cancelled'),
  ssoRefused('sso_refused'),
  noRole('no_role');

  @override
  final String wire;
  const SignInRefusal(this.wire);

  static SignInRefusal? fromWire(String s) => wireByName(values, s);
}

/// What a sign-in refusal says beside its code: the method's label and the
/// servers of `directory_unreachable` / `idp_unreachable`, the name of
/// `name_clash`, the IdP's words of `sso_cancelled` / `sso_refused`.
@freezed
abstract class RefusalFacts with _$RefusalFacts {
  const RefusalFacts._();

  const factory RefusalFacts({
    String? label,
    @Default(<String>[]) List<String> hosts,
    int? timeoutS,
    String? name,
    String? detail,
  }) = _RefusalFacts;

  /// From an error map; every field is optional, and a field of another
  /// type is left out (an error is never refused for its extras).
  factory RefusalFacts.fromError(Value? e) {
    String? text(String k) => switch (e?[k]) {
      VStr(:final v) => v,
      _ => null,
    };
    return RefusalFacts(
      label: text('label'),
      hosts: switch (e?['hosts']) {
        VArray(:final v) => [
          for (final h in v)
            if (h case VStr(:final v)) v,
        ],
        _ => switch (text('host')) {
          final h? => [h],
          null => const [],
        },
      },
      timeoutS: switch (e?['timeout_s']) {
        VInt(:final v) => v,
        _ => null,
      },
      name: text('name'),
      detail: text('detail') ?? text('error'),
    );
  }

  bool get isEmpty =>
      label == null &&
      hosts.isEmpty &&
      timeoutS == null &&
      name == null &&
      detail == null;
}

/// One way to sign in, as `/api/info` `sign_in[]` names it.
@freezed
abstract class SignInOption with _$SignInOption {
  const SignInOption._();

  const factory SignInOption({
    required String id,

    /// [SourceKind.unknown]: a kind of a newer gateway, which this client
    /// cannot sign in with.
    required SourceKind kind,
    required String label,
    @Default(SignInIcon.generic) SignInIcon icon,

    /// Every how many days a device key of this method's people needs a
    /// full sign-in (in place of `devices.password_every_days`). Null from
    /// a gateway older than the field (2026-12-22).
    int? reauthDays,
  }) = _SignInOption;

  /// `id`, `kind` and `label` are required; a `kind` this client does not
  /// know is [SourceKind.unknown], so the other methods still decode.
  factory SignInOption.fromValue(Value v, [String path = 'SignInOption']) {
    final m = WireMap.of(v, path);
    return SignInOption(
      id: m.str('id'),
      kind: SourceKind.of(m.str('kind')),
      label: m.str('label'),
      icon: SignInIcon.fromWire(m.strOr('icon', '')) ?? SignInIcon.generic,
      reauthDays: m.integerOrNull('reauth_days'),
    );
  }
}

/// `{url, attempt}` of `POST /api/sso/<id>/start`.
@freezed
abstract class SsoStarted with _$SsoStarted {
  const SsoStarted._();

  const factory SsoStarted({
    /// The IdP's address for the system browser.
    required String url,

    /// Names this sign-in at the exchange.
    required String attempt,
  }) = _SsoStarted;

  factory SsoStarted.fromValue(Value v) {
    final m = WireMap.of(v, 'SsoStarted');
    return SsoStarted(url: m.str('url'), attempt: m.str('attempt'));
  }
}

/// One claim of an ID token, as a test shows it.
@freezed
abstract class SsoClaim with _$SsoClaim {
  const factory SsoClaim({required String name, required String value}) =
      _SsoClaim;
}

/// What *Sign in as you to test* found (`/api/sso/exchange` `test`).
@freezed
abstract class SsoTest with _$SsoTest {
  const SsoTest._();

  const factory SsoTest({
    required String subject,
    required String name,
    required List<String> groups,

    /// The roles the groups give.
    required List<String> roles,
    required List<SsoClaim> claims,

    /// The rows of the method's attribute mapping as read (ADR 0061).
    @Default(<AttrRead>[]) List<AttrRead> attributes,
  }) = _SsoTest;

  factory SsoTest.fromValue(Value v, [String path = 'SsoTest']) {
    final m = WireMap.of(v, path);
    return SsoTest(
      subject: m.str('subject'),
      name: m.str('name'),
      groups: m.strings('groups'),
      roles: m.strings('roles'),
      claims: m.list('claims', (c, path) {
        final x = WireMap.of(c, path);
        return SsoClaim(name: x.str('name'), value: x.str('value'));
      }),
      attributes: m.listOr('attributes', AttrRead.fromValue),
    );
  }
}

/// A row of a method's groups → roles map.
@freezed
abstract class RoleMapRow with _$RoleMapRow {
  const RoleMapRow._();

  const factory RoleMapRow({required String group, required String role}) =
      _RoleMapRow;

  Value toValue() => VMap({'group': VStr(group), 'role': VStr(role)});
}

/// A sign-in method as an admin sees it (`GET /api/sign-in/methods`):
/// everything but the secret, of which only the day it was set.
@freezed
sealed class SignInMethodRecord with _$SignInMethodRecord {
  const SignInMethodRecord._();

  const factory SignInMethodRecord.oidc({
    required String id,
    required String label,
    @Default(SignInIcon.generic) SignInIcon icon,
    @Default(30) int reauthDays,
    @Default(<RoleMapRow>[]) List<RoleMapRow> roleMap,
    @Default(false) bool secretSet,

    /// Seconds since the Unix epoch; null while no secret is set.
    int? secretAt,

    /// The method comes from `wyrmd.json5` (a changed file wins).
    @Default(false) bool fromFile,

    /// Off: kept with its map and secret, offered to nobody (ADR 0060 §2.6).
    @Default(true) bool enabled,
    String? caPem,
    required String issuer,
    required String clientId,
    @Default(<String>[]) List<String> scopes,
    @Default('preferred_username') String nameClaim,
    @Default('groups') String groupsClaim,
    @Default(4) int recheckH,

    /// What to add in the IdP; null while the gateway has no public URL.
    String? redirectUri,

    /// When the discovery was last read, and the signing keys it gave.
    int? discoveredAt,
    int? keys,

    /// The identity attributes it reads (ADR 0061); null maps nothing.
    AttrMapping? attributes,
  }) = OidcMethodRecord;

  const factory SignInMethodRecord.ldap({
    required String id,
    required String label,
    @Default(SignInIcon.directory) SignInIcon icon,
    @Default(30) int reauthDays,
    @Default(<RoleMapRow>[]) List<RoleMapRow> roleMap,
    @Default(false) bool secretSet,
    int? secretAt,
    @Default(false) bool fromFile,
    @Default(true) bool enabled,
    String? caPem,
    @Default(<String>[]) List<String> urls,
    @Default(LdapTls.ldaps) LdapTls tls,
    required String bindDn,
    required String userBase,

    /// Empty: the gateway's default filter.
    @Default('') String userFilter,
    @Default(LdapGroupsBy.memberOf) LdapGroupsBy groups,
    @Default(true) bool nested,
    @Default(5) int timeoutS,
    String? groupBase,

    /// The identity attributes it reads (ADR 0061); null maps nothing.
    AttrMapping? attributes,
  }) = LdapMethodRecord;

  SignInKind get kind => switch (this) {
    OidcMethodRecord() => SignInKind.oidc,
    LdapMethodRecord() => SignInKind.ldap,
  };

  factory SignInMethodRecord.fromValue(
    Value v, [
    String path = 'SignInMethodRecord',
  ]) {
    final m = WireMap.of(v, path);
    final id = m.str('id');
    final label = m.str('label');
    final icon = SignInIcon.fromWire(m.strOr('icon', ''));
    final reauthDays = m.integer('reauth_days');
    final roleMap = m.list('role_map', (r, path) {
      final x = WireMap.of(r, path);
      return RoleMapRow(group: x.str('group'), role: x.str('role'));
    });
    final secretSet = m.boolean('secret_set');
    final secretAt = m.integerOrNull('secret_at');
    final fromFile = m.boolean('from_file');
    final enabled = m.booleanOr('enabled', true);
    final caPem = m.strOrNull('ca_pem');
    final attributes = AttrMapping.ofMethod(m);
    return switch (m.name('kind', SignInKind.values)) {
      SignInKind.oidc => SignInMethodRecord.oidc(
        id: id,
        label: label,
        icon: icon ?? SignInIcon.generic,
        reauthDays: reauthDays,
        roleMap: roleMap,
        secretSet: secretSet,
        secretAt: secretAt,
        fromFile: fromFile,
        enabled: enabled,
        caPem: caPem,
        issuer: m.str('issuer'),
        clientId: m.str('client_id'),
        scopes: m.strings('scopes'),
        nameClaim: m.str('name_claim'),
        groupsClaim: m.str('groups_claim'),
        recheckH: m.integer('recheck_h'),
        redirectUri: m.strOrNull('redirect_uri'),
        discoveredAt: m.integerOrNull('discovered_at'),
        keys: m.integerOrNull('keys'),
        attributes: attributes,
      ),
      SignInKind.ldap => SignInMethodRecord.ldap(
        id: id,
        label: label,
        icon: icon ?? SignInIcon.directory,
        reauthDays: reauthDays,
        roleMap: roleMap,
        secretSet: secretSet,
        secretAt: secretAt,
        fromFile: fromFile,
        enabled: enabled,
        caPem: caPem,
        urls: m.strings('urls'),
        tls: m.name('tls', LdapTls.values),
        bindDn: m.str('bind_dn'),
        userBase: m.str('user_base'),
        userFilter: m.str('user_filter'),
        groups: m.name('groups', LdapGroupsBy.values),
        nested: m.boolean('nested'),
        timeoutS: m.integer('timeout_s'),
        groupBase: m.strOrNull('group_base'),
        attributes: attributes,
      ),
    };
  }

  /// The body of `POST /api/sign-in/methods` ([create]: with `id` and
  /// `kind`) or `PUT …/<id>`. [secret] sets the client secret or the bind
  /// password; without it the one set stays.
  Map<String, Value> toBody({required bool create, String? secret}) {
    final ca = caPem;
    return {
      if (create) 'id': VStr(id),
      if (create) 'kind': VStr(kind.wire),
      'label': VStr(label),
      'reauth_days': VInt(reauthDays),
      'role_map': VArray([for (final r in roleMap) r.toValue()]),
      'enabled': VBool(enabled),
      if (ca != null && ca.trim().isNotEmpty) 'ca_pem': VStr(ca),
      if (secret != null && secret.isNotEmpty) 'secret': VStr(secret),
      // always named: this client knows the mapping, so it sends it whole
      ...AttrMapping.toBody(attributes),
      ...switch (this) {
        OidcMethodRecord(
          :final issuer,
          :final clientId,
          :final scopes,
          :final nameClaim,
          :final groupsClaim,
          :final recheckH,
        ) =>
          {
            'issuer': VStr(issuer),
            'client_id': VStr(clientId),
            if (scopes.isNotEmpty)
              'scopes': VArray([for (final s in scopes) VStr(s)]),
            'name_claim': VStr(nameClaim),
            'groups_claim': VStr(groupsClaim),
            'recheck_h': VInt(recheckH),
          },
        LdapMethodRecord(
          :final urls,
          :final tls,
          :final bindDn,
          :final userBase,
          :final userFilter,
          :final groups,
          :final nested,
          :final timeoutS,
          :final groupBase,
        ) =>
          {
            'urls': VArray([for (final u in urls) VStr(u)]),
            'tls': VStr(tls.wire),
            'bind_dn': VStr(bindDn),
            'user_base': VStr(userBase),
            if (userFilter.isNotEmpty) 'user_filter': VStr(userFilter),
            'groups': VStr(groups.wire),
            'nested': VBool(nested),
            'timeout_s': VInt(timeoutS),
            if (groupBase != null && groupBase.trim().isNotEmpty)
              'group_base': VStr(groupBase),
          },
      },
    };
  }
}

/// `GET /api/sign-in/methods`: the methods in order and the local mode.
@freezed
abstract class SignInSettings with _$SignInSettings {
  const SignInSettings._();

  const factory SignInSettings({
    @Default(<SignInMethodRecord>[]) List<SignInMethodRecord> methods,
    @Default(LocalMode.on) LocalMode local,

    /// False: the mode follows the rule (`on`; `admins_only` once a method
    /// exists) and no admin chose it.
    @Default(false) bool localSet,
  }) = _SignInSettings;

  factory SignInSettings.fromValue(Value v) {
    final m = WireMap.of(v, 'SignInSettings');
    return SignInSettings(
      methods: m.list('methods', SignInMethodRecord.fromValue),
      local: m.name('local', LocalMode.values),
      localSet: m.boolean('local_set'),
    );
  }
}

/// One step of a test with its time.
@freezed
abstract class SignInTestStep with _$SignInTestStep {
  const SignInTestStep._();

  const factory SignInTestStep({
    /// Null: a step this client does not know ([name] says which).
    required SignInStepKind? kind,
    required String name,
    required SignInStepState state,
    @Default(0) int ms,
    @Default('') String detail,
  }) = _SignInTestStep;

  factory SignInTestStep.fromValue(Value v, [String path = 'SignInTestStep']) {
    final m = WireMap.of(v, path);
    final name = m.str('step');
    return SignInTestStep(
      kind: SignInStepKind.fromWire(name),
      name: name,
      state: m.name('state', SignInStepState.values),
      ms: m.integer('ms'),
      detail: m.str('detail'),
    );
  }
}

/// The person an LDAP test found, with the roles their groups give.
@freezed
abstract class SignInTestFound with _$SignInTestFound {
  const factory SignInTestFound({
    required String name,
    required String dn,
    required List<String> groups,
    required List<String> roles,

    /// The attribute names the entry holds (those that can hold a secret
    /// left out), to map from (ADR 0061).
    @Default(<String>[]) List<String> names,

    /// The rows of the method's mapping as read for this person.
    @Default(<AttrRead>[]) List<AttrRead> attributes,
  }) = _SignInTestFound;
}

/// `POST /api/sign-in/methods/<id>/test` → `{steps, found?}`.
@freezed
abstract class SignInTestResult with _$SignInTestResult {
  const SignInTestResult._();

  const factory SignInTestResult({
    required List<SignInTestStep> steps,
    SignInTestFound? found,
  }) = _SignInTestResult;

  factory SignInTestResult.fromValue(Value v) {
    final m = WireMap.of(v, 'SignInTestResult');
    final f = m.mapOrNull('found');
    return SignInTestResult(
      steps: m.list('steps', SignInTestStep.fromValue),
      found: f == null
          ? null
          : SignInTestFound(
              name: f.str('name'),
              dn: f.str('dn'),
              groups: f.strings('groups'),
              roles: f.strings('roles'),
              names: f.stringsOr('names'),
              attributes: f.listOr('attributes', AttrRead.fromValue),
            ),
    );
  }
}

/// A request for access (`signin/api.rs` `request_value`).
@freezed
abstract class AccessRequest with _$AccessRequest {
  const AccessRequest._();

  const factory AccessRequest({
    required String id,
    required String user,
    @Default('') String message,

    /// Seconds since the Unix epoch.
    required int at,
    required AccessRequestState state,
    String? answeredBy,
    int? answeredAt,

    /// The role given.
    String? role,

    /// When the role ends; null: no end.
    int? until,

    /// The sign-in method of the person, and the groups it sent (the admin
    /// list only).
    String? source,
    @Default(<String>[]) List<String> groups,
  }) = _AccessRequest;

  factory AccessRequest.fromValue(Value v, [String path = 'AccessRequest']) {
    final m = WireMap.of(v, path);
    return AccessRequest(
      id: m.str('id'),
      user: m.str('user'),
      message: m.str('message'),
      at: m.integer('at'),
      state: m.name('state', AccessRequestState.values),
      answeredBy: m.strOrNull('answered_by'),
      answeredAt: m.integerOrNull('answered_at'),
      role: m.strOrNull('role'),
      until: m.integerOrNull('until'),
      source: m.strOrNull('source'),
      groups: m.stringsOr('groups'),
    );
  }

  static List<AccessRequest> listFromValue(Value v) => switch (v) {
    VArray(:final v) => [
      for (final (i, r) in v.indexed)
        AccessRequest.fromValue(r, 'AccessRequest[$i]'),
    ],
    _ => throw DecodeError.of('AccessRequest[]', 'an array', v),
  };
}

/// `GET /api/access-request`: the caller's request and whether the account
/// has a role now.
@freezed
abstract class AccessAsk with _$AccessAsk {
  const AccessAsk._();

  const factory AccessAsk({
    required AccessAskState state,
    @Default(<String>[]) List<String> roles,
    AccessRequest? request,
  }) = _AccessAsk;

  factory AccessAsk.fromValue(Value v) {
    final m = WireMap.of(v, 'AccessAsk');
    return AccessAsk(
      state: m.name('state', AccessAskState.values),
      roles: m.strings('roles'),
      request: m.has('request')
          ? AccessRequest.fromValue(m['request']!, 'AccessAsk.request')
          : null,
    );
  }
}

/// A role an admin added by hand on a company user.
@freezed
abstract class HandRole with _$HandRole {
  const factory HandRole({
    required String role,

    /// `user:<admin>`.
    required String by,
    required int at,

    /// When it ends; null: no end.
    int? until,
  }) = _HandRole;

  /// One `by_hand` row of `/api/users/<name>` and `/api/me`.
  static HandRole fromValue(Value v, String path) {
    final x = WireMap.of(v, path);
    return HandRole(
      role: x.str('role'),
      by: x.str('by'),
      at: x.integer('at'),
      until: x.integerOrNull('until'),
    );
  }
}

/// `GET /api/users/<name>`: where the account comes from, the roles from
/// its groups and the roles by hand.
@freezed
abstract class GatewayUserDetail with _$GatewayUserDetail {
  const GatewayUserDetail._();

  const factory GatewayUserDetail({
    required String name,
    @Default(false) bool disabled,

    /// The roles in force now (groups and by hand).
    required List<String> roles,
    @Default(0) int devices,

    /// `local`, or the id of a sign-in method.
    required String source,
    String? sourceLabel,

    /// Null for a local account and for a method that was removed;
    /// [SourceKind.unknown] for a kind this client does not know.
    SourceKind? sourceKind,
    String? subject,
    @Default(<String>[]) List<String> groups,
    @Default(<String>[]) List<String> groupRoles,

    /// The last sign-in and the last re-check, seconds since the Unix
    /// epoch; null for a local account.
    int? signedIn,
    int? checked,
    @Default(<HandRole>[]) List<HandRole> byHand,

    /// The identity attributes the gateway holds for the person now
    /// (ADR 0061), when they were read, and how they stand.
    @Default(<String, IdentityAttr>{}) Map<String, IdentityAttr> attrs,
    int? attrsAt,
    @Default(AttrState.none) AttrState attrsState,
  }) = _GatewayUserDetail;

  /// The source of a local account.
  static const localSource = 'local';

  bool get isLocal => source == localSource;

  factory GatewayUserDetail.fromValue(Value v) {
    final m = WireMap.of(v, 'GatewayUserDetail');
    return GatewayUserDetail(
      name: m.str('name'),
      disabled: m.boolean('disabled'),
      roles: m.strings('roles'),
      devices: m.integer('devices'),
      source: m.str('source'),
      sourceLabel: m.strOrNull('source_label'),
      sourceKind: SourceKind.fromWire(m.strOrNull('source_kind')),
      subject: m.strOrNull('subject'),
      groups: m.stringsOr('groups'),
      groupRoles: m.stringsOr('group_roles'),
      signedIn: m.integerOrNull('signed_in'),
      checked: m.integerOrNull('checked'),
      byHand: m.listOr('by_hand', HandRole.fromValue),
      attrs: IdentityAttr.mapOf(m['attrs']),
      attrsAt: m.integerOrNull('attrs_at'),
      attrsState: AttrState.fromWire(m.strOr('attrs_state', '')),
    );
  }
}
