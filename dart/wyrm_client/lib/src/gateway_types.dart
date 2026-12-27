// The typed shapes of the gateway's HTTP API (crates/wyrm-gateway, ADR 0009,
// ADR 0050): the closed sets as enums and each reply as a model with one
// decoder, `fromValue`. A reply that does not have its shape throws a
// `DecodeError` naming the field; `WyrmGateway` turns it into a
// `WyrmException` with status `invalid_message`.
//
// The sources of truth, checked by `test/wire_sources_test.dart`:
// `devices.rs` (PLATFORMS, KeyAlg, StepUp, the record states), `http.rs`
// (the refusal codes), `lib.rs` (`/api/info`), ADR 0050 (`role`).

import 'dart:typed_data';

import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart';

import 'attr_types.dart';
import 'sign_in_types.dart';
import 'viewer_types.dart';

part 'gateway_types.freezed.dart';

/// The platform of a device record (`devices.rs` `PLATFORMS`).
///
/// The set grows (`web` is planned for passkeys): a record with a platform
/// this client does not know decodes with `platform: null`, so one new
/// platform never fails a whole device list.
enum DevicePlatform implements WireName {
  macos('macos'),
  windows('windows'),
  ios('ios'),
  android('android');

  @override
  final String wire;
  const DevicePlatform(this.wire);

  static DevicePlatform? fromWire(String s) => wireByName(values, s);
}

/// The signature scheme of a device key (`devices.rs` `KeyAlg`). Closed: a
/// record with another one is a [DecodeError].
enum DeviceAlg implements WireName {
  /// ECDSA P-256 with SHA-256 (Secure Enclave, Android Keystore).
  es256('es256'),

  /// RSASSA-PKCS1-v1_5 with SHA-256 (Windows Hello).
  rs256('rs256');

  @override
  final String wire;
  const DeviceAlg(this.wire);

  static DeviceAlg? fromWire(String s) => wireByName(values, s);
}

/// The state of a device record (`/api/devices`). Closed.
enum GatewayDeviceState implements WireName {
  /// It can log in.
  active('active'),

  /// Removed by an admin (a tombstone) or by its owner.
  removed('removed'),

  /// Signed out everywhere, or its password is due.
  signedOut('signed_out');

  @override
  final String wire;
  const GatewayDeviceState(this.wire);

  static GatewayDeviceState? fromWire(String s) => wireByName(values, s);
}

/// `gateway.devices.step_up` (`devices.rs` `StepUp`). Closed.
enum StepUp implements WireName {
  /// Nothing more than the session.
  none('none'),

  /// Every request at `config` level needs a confirmed session.
  config('config');

  @override
  final String wire;
  const StepUp(this.wire);

  static StepUp? fromWire(String s) => wireByName(values, s);
}

/// The role of the broker behind a gateway (`/api/info` `role`, ADR 0036,
/// ADR 0050 §2). Closed.
enum GatewayRole implements WireName {
  active('active'),
  standby('standby');

  @override
  final String wire;
  const GatewayRole(this.wire);

  static GatewayRole? fromWire(String s) => wireByName(values, s);
}

/// The `code` of a gateway refusal (ADR 0050; `http.rs` `From<Refused>`).
///
/// The set grows: [WyrmException.refusal] is null for a code this client
/// does not know, and [WyrmException.code] keeps the text.
enum GatewayRefusal implements WireName {
  deviceRemoved('device_removed'),
  passwordChanged('password_changed'),
  passwordDue('password_due'),
  devicesOff('devices_off'),
  confirmRequired('confirm_required'),
  passwordRequired('password_required'),
  tooManyDevices('too_many_devices'),
  badPassword('bad_password'),
  originNotAllowed('origin_not_allowed');

  @override
  final String wire;
  const GatewayRefusal(this.wire);

  static GatewayRefusal? fromWire(String s) => wireByName(values, s);
}

/// `GET /api/info` (ADR 0050 §2.2, decision 10).
@freezed
abstract class GatewayInfo with _$GatewayInfo {
  const GatewayInfo._();

  const factory GatewayInfo({
    required String site,
    required String version,
    required bool tls,
    @Default(GatewayRole.active) GatewayRole role,

    /// The standby's `host:port`, when the active announces one.
    String? pair,

    /// The upstream sites of the broker.
    @Default(<String>[]) List<String> up,

    /// The oldest Studio the gateway serves.
    @Default('0') String minStudio,

    /// The CA code (32 hex digits), over TLS when the broker knows its CA.
    /// Sent by an untrusted server: a client computes its own from [ca].
    String? caFp,

    /// The CA certificate (DER).
    Uint8List? ca,

    /// The DNS and IP names of the gateway's certificate.
    @Default(<String>[]) List<String> names,
    @Default(DevicePolicy()) DevicePolicy devices,

    /// The company sign-in methods in the order to offer them (ADR 0060).
    @Default(<SignInOption>[]) List<SignInOption> signIn,

    /// Who may log in with a local account.
    @Default(LocalAccess.on) LocalAccess local,

    /// What the gateway serves that a client asks for only when told.
    @Default(GatewayFeatures()) GatewayFeatures features,

    /// The site lets HTML pages of a view set values and run actions
    /// (`gateway.artifacts.writes`, ADR 0058); a gateway older than the
    /// switch does not forbid it.
    @Default(true) bool artifactWrites,
  }) = _GatewayInfo;

  /// ADR 0050 decision 10: `site`, `version`, `tls`, `role`, `devices`,
  /// `min_studio` and `up` are required (all came with the endpoint);
  /// `pair`, `ca_fp`, `ca` and `names` are optional, and so are `sign_in`
  /// and `local` (ADR 0060): a gateway older than them has no method and
  /// local accounts for everyone; `artifact_writes` (ADR 0058) too.
  factory GatewayInfo.fromValue(Value v) {
    final m = WireMap.of(v, 'GatewayInfo');
    return GatewayInfo(
      site: m.str('site'),
      version: m.str('version'),
      tls: m.boolean('tls'),
      role: m.name('role', GatewayRole.values),
      pair: m.strOrNull('pair'),
      up: m.strings('up'),
      minStudio: m.str('min_studio'),
      caFp: m.strOrNull('ca_fp'),
      ca: m.bytesOrNull('ca'),
      names: m.stringsOr('names'),
      devices: DevicePolicy.fromValue(
        VMap(m.map('devices').fields),
        'GatewayInfo.devices',
      ),
      signIn: m.listOr('sign_in', SignInOption.fromValue),
      local: LocalAccess.of(m.strOr('local', LocalMode.on.wire)),
      features: m.has('features')
          ? GatewayFeatures.fromValue(
              VMap(m.map('features').fields),
              'GatewayInfo.features',
            )
          : const GatewayFeatures(),
      artifactWrites: m.booleanOr('artifact_writes', true),
    );
  }
}

/// `gateway.devices` as `/api/info` tells it (`devices.rs` `DevicePolicy`).
@freezed
abstract class DevicePolicy with _$DevicePolicy {
  const DevicePolicy._();

  const factory DevicePolicy({
    @Default(false) bool enabled,
    @Default(5) int maxPerUser,
    @Default(30) int passwordEveryDays,
    @Default(30) int idleLockMaxMin,
    @Default(StepUp.none) StepUp stepUp,
    @Default(false) bool allowDeviceCredential,
  }) = _DevicePolicy;

  /// Every field is required (`devices.rs` `DevicePolicy::to_value`); the
  /// defaults above are for a gateway that sends no policy.
  factory DevicePolicy.fromValue(Value v, [String path = 'DevicePolicy']) {
    final m = WireMap.of(v, path);
    return DevicePolicy(
      enabled: m.boolean('enabled'),
      maxPerUser: m.integer('max_per_user'),
      passwordEveryDays: m.integer('password_every_days'),
      idleLockMaxMin: m.integer('idle_lock_max_min'),
      stepUp: m.name('step_up', StepUp.values),
      allowDeviceCredential: m.boolean('allow_device_credential'),
    );
  }
}

/// A device record (`GET /api/devices`, `devices.rs` `devices_of`).
@freezed
abstract class GatewayDevice with _$GatewayDevice {
  const GatewayDevice._();

  const factory GatewayDevice({
    required String id,
    required String name,

    /// Null: a platform this client does not know ([DevicePlatform]).
    required DevicePlatform? platform,
    @Default(DeviceAlg.es256) DeviceAlg alg,

    /// Seconds since the Unix epoch.
    @Default(0) int added,
    @Default(0) int lastUsed,
    @Default(0) int passwordAt,
    @Default(0) int passwordDueAt,
    @Default(GatewayDeviceState.active) GatewayDeviceState state,

    /// The device of this session.
    @Default(false) bool thisSession,
    String? removedBy,
    int? removedAt,
  }) = _GatewayDevice;

  /// Every field is required (`devices.rs` `devices_of`) except
  /// `removed_by` and `removed_at`, which a removed record carries.
  factory GatewayDevice.fromValue(Value v, [String path = 'GatewayDevice']) {
    final m = WireMap.of(v, path);
    return GatewayDevice(
      id: m.str('id'),
      name: m.str('name'),
      platform: DevicePlatform.fromWire(m.str('platform')),
      alg: m.name('alg', DeviceAlg.values),
      added: m.integer('added'),
      lastUsed: m.integer('last_used'),
      passwordAt: m.integer('password_at'),
      passwordDueAt: m.integer('password_due_at'),
      state: m.name('state', GatewayDeviceState.values),
      thisSession: m.boolean('this'),
      removedBy: m.strOrNull('removed_by'),
      removedAt: m.integerOrNull('removed_at'),
    );
  }

  /// An array of records.
  static List<GatewayDevice> listFromValue(Value v) => switch (v) {
    VArray(:final v) => [
      for (final (i, d) in v.indexed)
        GatewayDevice.fromValue(d, 'GatewayDevice[$i]'),
    ],
    _ => throw DecodeError.of('GatewayDevice[]', 'an array', v),
  };
}

/// A user of the gateway (`GET /api/users`). Roles are the gateway's role
/// names, which an admin defines: text, not a closed set.
@freezed
abstract class GatewayUser with _$GatewayUser {
  const GatewayUser._();

  const factory GatewayUser(
    String name,
    List<String> roles, {
    @Default(false) bool disabled,

    /// Devices that can log in (ADR 0050).
    @Default(0) int devices,

    /// Where the account comes from (ADR 0060): `local`, or the id of a
    /// company sign-in method, with its label and kind while the gateway
    /// still has the method.
    @Default(GatewayUserDetail.localSource) String source,
    String? sourceLabel,
    SourceKind? sourceKind,
  }) = _GatewayUser;

  bool get isLocal => source == GatewayUserDetail.localSource;

  /// `name`, `roles` and `disabled` are required; `devices` came with ADR
  /// 0050 (2026-11-14) and is 0 from an older gateway; `source` came with
  /// ADR 0060 (2026-12-13) and is `local` from an older gateway;
  /// `source_kind` of a kind this client does not know is
  /// [SourceKind.unknown].
  factory GatewayUser.fromValue(Value v, [String path = 'GatewayUser']) {
    final m = WireMap.of(v, path);
    return GatewayUser(
      m.str('name'),
      m.strings('roles'),
      disabled: m.boolean('disabled'),
      devices: m.integerOr('devices', 0),
      source: m.strOr('source', GatewayUserDetail.localSource),
      sourceLabel: m.strOrNull('source_label'),
      sourceKind: SourceKind.fromWire(m.strOrNull('source_kind')),
    );
  }

  /// An array of users.
  static List<GatewayUser> listFromValue(Value v) => switch (v) {
    VArray(:final v) => [
      for (final (i, u) in v.indexed)
        GatewayUser.fromValue(u, 'GatewayUser[$i]'),
    ],
    _ => throw DecodeError.of('GatewayUser[]', 'an array', v),
  };
}

/// A section of a site (spec 01) that `/api/me` tells a reach for
/// (`reach.rs` `Section`). The set may grow: a section this client does not
/// know is skipped.
enum SiteSection implements WireName {
  downstream('downstream'),
  dataflows('dataflows'),
  storage('storage'),
  upstream('upstream'),
  pub('pub'),
  sys('sys');

  @override
  final String wire;
  const SiteSection(this.wire);

  static SiteSection? fromWire(String s) => wireByName(values, s);
}

/// What the grants reach in one section (`reach.rs` `SectionReach`): [any]
/// is the highest level at which some part of it is reachable, [all] the
/// level that covers all of it.
@freezed
abstract class SectionReach with _$SectionReach {
  const SectionReach._();

  const factory SectionReach({
    @Default(Perm.none) Perm any,
    @Default(Perm.none) Perm all,
  }) = _SectionReach;

  factory SectionReach.fromValue(Value v, String path) {
    final m = WireMap.of(v, path);
    return SectionReach(any: m.perm('any'), all: m.perm('all'));
  }
}

/// What the grants reach, per section (`reach` of `GET /api/me`, ADR 0062),
/// computed by the gateway with the check it applies to every request. A
/// key of a downstream site is checked as the own site's, so one answer
/// per section holds for every site the gateway reaches.
@freezed
abstract class SessionReach with _$SessionReach {
  const SessionReach._();

  const factory SessionReach({
    @Default(<SiteSection, SectionReach>{})
    Map<SiteSection, SectionReach> sections,
  }) = _SessionReach;

  /// The reach of [section]; `none` when it is not told.
  SectionReach of(SiteSection section) =>
      sections[section] ?? const SectionReach();

  /// Some part of [section] is reachable at [need].
  bool reaches(SiteSection section, Perm need) => of(section).any >= need;

  factory SessionReach.fromValue(Value v, String path) {
    final m = WireMap.of(v, path);
    return SessionReach(
      sections: {
        // a section this client does not know is skipped
        for (final MapEntry(:key, :value) in m.fields.entries)
          ?SiteSection.fromWire(key): SectionReach.fromValue(
            value,
            '$path.$key',
          ),
      },
    );
  }
}

/// What a gateway serves that a client asks for only when told (`features`
/// of `/api/info`, ADR 0062). A gateway older than the field serves none.
@freezed
abstract class GatewayFeatures with _$GatewayFeatures {
  const GatewayFeatures._();

  const factory GatewayFeatures({
    /// The WebSocket op `me` ([WyrmApi.me]).
    @Default(false) bool meStream,

    /// `/api/viewers…`, the signed headers of a viewer server and
    /// `return: "viewer:<id>"` (ADR 0078).
    @Default(false) bool viewers,

    /// `POST /api/viewer-session`: a session cut to one project (ADR 0078).
    @Default(false) bool viewerSession,
  }) = _GatewayFeatures;

  factory GatewayFeatures.fromValue(Value v, String path) {
    final m = WireMap.of(v, path);
    return GatewayFeatures(
      meStream: m.booleanOr('me_stream', false),
      viewers: m.booleanOr('viewers', false),
      viewerSession: m.booleanOr('viewer_session', false),
    );
  }
}

/// Who the session is (`GET /api/me`): `{sub, roles, grants, max, exp,
/// site}`, and for a company account where its roles come from (`source`,
/// `source_label`, `source_kind`, `groups`, `group_roles`, `by_hand`; ADR
/// 0060 §3.2).
/// Levels come as names; codes are read too. Since ADR 0062 also `reach`
/// and `admin` (null from an older gateway). The WebSocket `me` stream
/// sends the same document.
@freezed
abstract class GatewayIdentity with _$GatewayIdentity {
  const GatewayIdentity._();

  const factory GatewayIdentity({
    /// `user:<name>` (or `user:<name>@<site>` below an upstream).
    required String sub,
    required List<String> roles,
    required List<Grant> grants,

    /// The highest level any grant gives.
    required Perm max,

    /// Session expiry, seconds since the Unix epoch.
    required int exp,

    /// The site this gateway serves.
    required String site,

    /// The sign-in method of a company account, by id and as it is named;
    /// null for a local account.
    String? source,
    String? sourceLabel,

    /// The kind of that method as the wire names it (`oidc`, `ldap`); null
    /// for a local account or a method removed since.
    String? sourceKind,

    /// The groups the company sent at the last sign-in or re-check.
    @Default(<String>[]) List<String> groups,

    /// The roles those groups gave.
    @Default(<String>[]) List<String> groupRoles,

    /// The roles an admin gave by hand, with their ends.
    @Default(<HandRole>[]) List<HandRole> byHand,

    /// What the grants reach per section; null from a gateway older than
    /// ADR 0062.
    SessionReach? reach,

    /// The user management endpoints answer this user (`config` on all of
    /// `sys`); null from a gateway older than ADR 0062.
    bool? admin,

    /// The person's own identity attributes (ADR 0061): in the gateway's
    /// memory only, never a right. Empty for a local account.
    @Default(<String, IdentityAttr>{}) Map<String, IdentityAttr> attrs,

    /// When they were read, seconds since the Unix epoch.
    int? attrsAt,
    @Default(AttrState.none) AttrState attrsState,

    /// The project this session is cut to (ADR 0078); null for every other
    /// session.
    ViewerScope? viewer,

    /// `https://<name>` of this gateway behind Cloudflare Tunnel (ADR 0080):
    /// the same gateway at a second address. Told to a person's session
    /// only; null without a tunnel and from an older gateway.
    String? tunnel,

    /// The code of the CA of this gateway's certificate, told with [tunnel]:
    /// through the tunnel no client sees that certificate. Null from a
    /// gateway without TLS and from an older one.
    String? caFp,
  }) = _GatewayIdentity;

  factory GatewayIdentity.fromValue(Value v) {
    final m = WireMap.of(v, 'GatewayIdentity');
    return GatewayIdentity(
      sub: m.str('sub'),
      roles: m.strings('roles'),
      grants: m.list('grants', (g, path) {
        final x = WireMap.of(g, path);
        return Grant(x.str('k'), x.perm('p'));
      }),
      max: m.perm('max'),
      exp: m.integer('exp'),
      site: m.str('site'),
      source: m.strOrNull('source'),
      sourceLabel: m.strOrNull('source_label'),
      sourceKind: m.strOrNull('source_kind'),
      groups: m.stringsOr('groups'),
      groupRoles: m.stringsOr('group_roles'),
      byHand: m.listOr('by_hand', HandRole.fromValue),
      reach: m.has('reach')
          ? SessionReach.fromValue(
              VMap(m.map('reach').fields),
              'GatewayIdentity.reach',
            )
          : null,
      admin: m.booleanOrNull('admin'),
      attrs: IdentityAttr.mapOf(m['attrs']),
      attrsAt: m.integerOrNull('attrs_at'),
      attrsState: AttrState.fromWire(m.strOr('attrs_state', '')),
      viewer: m.has('viewer')
          ? ViewerScope.fromValue(
              VMap(m.map('viewer').fields),
              'GatewayIdentity.viewer',
            )
          : null,
      tunnel: m.strOrNull('tunnel'),
      caFp: m.strOrNull('ca_fp'),
    );
  }
}

/// `{session, exp}` of a login (`/api/login`, `/api/device/login`).
@freezed
abstract class GatewaySession with _$GatewaySession {
  const GatewaySession._();

  const factory GatewaySession({
    required String session,

    /// Seconds since the Unix epoch; 0 when the gateway did not say.
    @Default(0) int exp,

    /// `code: "no_role"` (ADR 0060 §3.3): a company account signed in with
    /// no role. The session reaches `/api/me`, the access request and the
    /// sign-out, nothing else.
    @Default(false) bool noRole,

    /// The groups the IdP or the directory sent, with [noRole].
    @Default(<String>[]) List<String> groups,
  }) = _GatewaySession;

  factory GatewaySession.fromValue(Value v) {
    final m = WireMap.of(v, 'GatewaySession');
    return GatewaySession(
      session: m.str('session'),
      exp: m.integerOr('exp', 0),
      noRole: m.strOrNull('code') == SignInRefusal.noRole.wire,
      groups: m.stringsOr('groups'),
    );
  }

  @override
  String toString() => 'GatewaySession(exp: $exp, noRole: $noRole)';
}
