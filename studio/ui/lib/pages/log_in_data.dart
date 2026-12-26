import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:localization/localization.dart';

import '../indicators/app_icon.dart';
import '../indicators/device_os.dart';
import '../indicators/unlock_method.dart';
import '../models/tone.dart';
import '../models/value_changed.dart';

// What the log-in page is drawn from (docs/design/specs/login.md,
// unlock-discover.md), as typed values: the connector maps the domain into
// these; `LogInScreen` words them in the language on screen and draws them
// with `LogInPage` (studio-rules §3, §5).

/// The three steps of the log-in page (login.md §3).
enum LogInStage {
  /// The list of brokers.
  broker,

  /// Something stands before the broker picked, or its answer is awaited.
  way,

  /// The ways to log in it allows.
  signIn;

  /// Its name in the bar of the steps.
  String get label => switch (this) {
    broker => S.current.logInStepBroker,
    way => S.current.logInStepWay,
    signIn => S.current.logInStepSignIn,
  };
}

/// What is known of a broker before a log-in, as its dot and its line show
/// it.
enum BrokerState {
  unknown(Tone.neutral),

  /// It is being asked.
  checking(Tone.neutral),
  answered(Tone.good),
  notTrusted(Tone.warn),
  behindAccess(Tone.warn),
  down(Tone.bad);

  const BrokerState(this.tone);

  final Tone tone;

  /// What the line says of it; [ms] is how long the answer took. Null:
  /// nothing.
  String? text(int? ms) => switch (this) {
    unknown => null,
    checking => S.current.brokerChecking,
    answered => S.current.gatewayAnswered(ms ?? 0),
    notTrusted => S.current.brokerNotTrusted,
    behindAccess => S.current.brokerBehindAccess,
    down => S.current.gatewayNoAnswer,
  };
}

/// A broker of the page: a row of the person's own, or the one picked. Its
/// [text] is the gateway and the standby it is picked with, [name] its site
/// or short name, [host] its `host:port`.
final class BrokerData extends Equatable {
  const BrokerData({
    required this.text,
    required this.name,
    required this.host,
    required this.state,
    this.withStandby = false,
    this.ms,
    this.current = false,
  });

  final String text;
  final String name;
  final String host;
  final bool withStandby;
  final BrokerState state;

  /// How long its last answer took; null without one.
  final int? ms;

  /// The broker used now.
  final bool current;

  @override
  List<Object?> get props => [
    text,
    name,
    host,
    withStandby,
    state,
    ms,
    current,
  ];
}

/// The footer's TLS line of the field's gateway.
sealed class TlsNote extends Equatable {
  const TlsNote(this.site);

  /// `TLS · <site> CA, not trusted yet`: the lock is amber.
  const factory TlsNote.notTrusted(String site) = TlsNotTrustedNote;

  /// `TLS · CA pinned for <site>`.
  const factory TlsNote.pinned(String site) = TlsPinnedNote;

  /// `TLS · certificate of the <site> CA`.
  const factory TlsNote.certificate(String site) = TlsCertificateNote;

  final String site;

  String get text => switch (this) {
    TlsNotTrustedNote() => S.current.tlsNotTrusted(site),
    TlsPinnedNote() => S.current.tlsPinned(site),
    TlsCertificateNote() => S.current.tlsCertificateOf(site),
  };

  /// The lock's colour.
  Tone get tone => switch (this) {
    TlsNotTrustedNote() => Tone.warn,
    TlsPinnedNote() || TlsCertificateNote() => Tone.good,
  };

  @override
  List<Object?> get props => [site];
}

final class TlsNotTrustedNote extends TlsNote {
  const TlsNotTrustedNote(super.site);
}

final class TlsPinnedNote extends TlsNote {
  const TlsPinnedNote(super.site);
}

final class TlsCertificateNote extends TlsNote {
  const TlsCertificateNote(super.site);
}

/// No gateway of the broker answered: the alert of the way.
final class UnreachableData extends Equatable {
  const UnreachableData({required this.gateway, this.reason, this.standby});

  /// The main gateway's address (never with `user:password@`: the field
  /// refuses one).
  final String gateway;

  /// What the last probe said (`connection refused after 3 ms`).
  final AnswerWhy? reason;

  /// The standby's `host:port`, when one is set.
  final String? standby;

  @override
  List<Object?> get props => [gateway, reason, standby];
}

/// A step of the welcome's preload (login.md §5); the welcome lists only
/// those the role reaches (ADR 0062).
enum WelcomeStep { tree, flows, blocks, links, sites }

/// Logged in, the tree opening (login.md §5).
final class WelcomeData extends Equatable {
  const WelcomeData({
    required this.user,
    required this.site,
    required this.otherSites,
    required this.links,
    required this.step,
    required this.late,
    this.role,
    this.via,
    this.groupRoles = const [],
    this.handRoles = const [],
    this.steps = WelcomeStep.values,
  });

  final String user;
  final String site;

  /// The steps of the preload, in order.
  final List<WelcomeStep> steps;

  /// The roles the company groups gave (ADR 0060 §3.2).
  final List<String> groupRoles;

  /// The roles an admin gave by hand.
  final List<WelcomeHandRole> handRoles;

  /// The company sign-in the session came from, as the gateway names it;
  /// null for a local account.
  final String? via;

  /// The other sites the user reaches.
  final List<String> otherSites;

  /// The role on the site; null or empty while not known.
  final String? role;

  /// How many links the first list holds.
  final int links;

  /// The preload step running, 0-based.
  final int step;

  /// The steps that did not finish in time.
  final Set<int> late;

  @override
  List<Object?> get props => [
    user,
    site,
    otherSites,
    role,
    links,
    step,
    late,
    via,
    groupRoles,
    handRoles,
    steps,
  ];
}

/// A role an admin gave by hand, as the Welcome names it.
final class WelcomeHandRole extends Equatable {
  const WelcomeHandRole({required this.role, required this.by, this.until});

  final String role;

  /// `user:<admin>`.
  final String by;

  /// When it ends; null: no end.
  final DateTime? until;

  @override
  List<Object?> get props => [role, by, until];
}

/// After a password log-in: `Unlock with <name> next time?` (board
/// `UnlockOffer`).
final class OfferData extends Equatable {
  const OfferData({
    required this.method,
    required this.os,
    required this.biometric,
    required this.site,
    required this.user,
    required this.role,
    required this.maxPerUser,
    required this.passwordEveryDays,
    this.via,
    this.standbyHost,
    this.busy = false,
  });

  final UnlockMethod method;

  /// The computer Studio runs on.
  final DeviceOs os;

  /// A biometric is here; without one the offer only says so.
  final bool biometric;
  final String site;
  final String user;
  final String role;
  final int maxPerUser;

  /// Every how many days the site asks this account for a full sign-in:
  /// the password of a local account, a sign-in with [via] of a company
  /// one. Null: the gateway did not say (the offer names no number).
  final int? passwordEveryDays;

  /// The company sign-in of the account, as it is named; null for a local
  /// account.
  final String? via;

  /// The standby's host, when the field has one.
  final String? standbyHost;

  /// The key is being made.
  final bool busy;

  @override
  List<Object?> get props => [
    method,
    os,
    biometric,
    site,
    user,
    role,
    maxPerUser,
    passwordEveryDays,
    via,
    standbyHost,
    busy,
  ];
}

/// Which unlock form the page shows (unlock-discover.md §2).
enum UnlockForm {
  /// `Welcome back`: the round button.
  unlock,

  /// The gateway checks the signed key.
  checking,

  /// The password, the key kept.
  fallback,

  /// Fingerprints or faces changed: the key is gone.
  changed,

  /// The gateway refused the key.
  signedOut,

  /// No biometric unlock on this computer.
  noBiometrics;

  /// The round button shows, not the password.
  bool get biometric => switch (this) {
    unlock || checking => true,
    fallback || changed || signedOut || noBiometrics => false,
  };
}

/// Why the gateway refused the key (board `UnlockSignedOut`).
enum SignedOutWhy { removed, passwordChanged, passwordDue, devicesOff, unknown }

/// Why the page fell back to the password (board `UnlockFallback`).
enum FallbackWhy { lockedOut, notOpened }

/// The unlock form while a device key is in play.
final class UnlockData extends Equatable {
  const UnlockData({
    required this.form,
    required this.method,
    required this.os,
    required this.site,
    required this.user,
    required this.passwordEveryDays,
    required this.version,
    this.fallback,
    this.signedOut,
    this.linux = false,
    this.role,
    this.lastUsed,
    this.keyShown = false,
    this.keyAdded,
    this.tlsSite,
    this.reEnable = false,
    this.via,
    this.sso,
  });

  final UnlockForm form;
  final FallbackWhy? fallback;
  final SignedOutWhy? signedOut;
  final UnlockMethod method;

  /// The computer Studio runs on.
  final DeviceOs os;

  /// It is Linux (the no-biometric notice says so).
  final bool linux;
  final String site;
  final String user;

  /// The role of the key's user on the site; null while not known.
  final String? role;

  /// Every how many days the site asks the key's account for a full
  /// sign-in; null when the gateway did not say (a company account on a
  /// gateway older than `reauth_days` in `/api/info`, or of a method it no
  /// longer offers): the notice names no number.
  final int? passwordEveryDays;

  /// When the key last unlocked; null for a password log-in.
  final DateTime? lastUsed;

  /// The footer names the key (`Key in … · added …`), not the TLS line.
  final bool keyShown;

  /// When the key was made; null when not known.
  final DateTime? keyAdded;

  /// The site of the TLS line of an `https` gateway; null for none.
  final String? tlsSite;

  /// `Turn <name> on again after I log in` is offered.
  final bool reEnable;

  /// Studio's version, in the footer.
  final String version;

  /// The company sign-in the account uses (`Microsoft Entra ID`, `CORP`):
  /// the card says *via* it (company-signin.md §1 *Welcome*); null for a
  /// local account, or one the gateway no longer offers.
  final String? via;

  /// The account signs in with this OpenID Connect method: where the card
  /// would ask for a password (a fallback, `password_due` after
  /// `reauth_days`), it offers the method's button instead.
  final SsoMethodData? sso;

  @override
  List<Object?> get props => [
    via,
    sso,
    form,
    fallback,
    signedOut,
    method,
    os,
    linux,
    site,
    user,
    role,
    passwordEveryDays,
    lastUsed,
    keyShown,
    keyAdded,
    tlsSite,
    reEnable,
    version,
  ];
}

/// A tag of a found row (unlock-discover.md §4).
enum FoundTagKind {
  usedBefore(Tone.good),
  activeStandby(Tone.ember),
  downstream(Tone.neutral),
  fresh(Tone.warn),
  plainHttp(Tone.bad);

  const FoundTagKind(this.tone);

  final Tone tone;

  /// Its words; a downstream names the sites [up].
  String label(List<String> up) => switch (this) {
    usedBefore => S.current.tagUsedBefore,
    activeStandby => S.current.tagActiveStandby,
    downstream => S.current.tagDownstreamOf(up.join(', ')),
    fresh => S.current.tagNew,
    plainHttp => S.current.tagPlainHttp,
  };
}

/// What is known of a found row's CA.
sealed class FoundCa extends Equatable {
  const FoundCa();

  /// Plain HTTP on this computer.
  const factory FoundCa.plain() = FoundCaPlain;

  /// Pinned for [site].
  const factory FoundCa.pinned(String site) = FoundCaPinned;

  /// Trusted by this computer.
  const factory FoundCa.trusted() = FoundCaTrusted;

  /// Signed by the CA pinned for [site].
  const factory FoundCa.knownAs(String site) = FoundCaKnownAs;

  /// Its own CA: check the code.
  const factory FoundCa.fresh() = FoundCaFresh;

  String get text => switch (this) {
    FoundCaPlain() => S.current.notePlain,
    FoundCaPinned(:final site) => S.current.notePinned(site),
    FoundCaTrusted() => S.current.noteTrusted,
    FoundCaKnownAs(:final site) => S.current.noteKnownAs(site),
    FoundCaFresh() => S.current.noteNew,
  };
}

final class FoundCaPlain extends FoundCa {
  const FoundCaPlain();
  @override
  List<Object?> get props => const [];
}

final class FoundCaPinned extends FoundCa {
  const FoundCaPinned(this.site);
  final String site;
  @override
  List<Object?> get props => [site];
}

final class FoundCaTrusted extends FoundCa {
  const FoundCaTrusted();
  @override
  List<Object?> get props => const [];
}

final class FoundCaKnownAs extends FoundCa {
  const FoundCaKnownAs(this.site);
  final String site;
  @override
  List<Object?> get props => [site];
}

final class FoundCaFresh extends FoundCa {
  const FoundCaFresh();
  @override
  List<Object?> get props => const [];
}

/// Why a found row cannot be picked.
enum FoundProblemKind {
  plainHttp,
  noInfo,
  studioTooOld,
  codeMismatch,
  noName,
  noAnswer,
  noCa;

  /// Its words, with the [detail] it came with (a version) and [why]
  /// there was no answer.
  String text(String detail, {AnswerWhy? why}) => switch (this) {
    plainHttp => S.current.problemPlainHttp,
    noInfo => S.current.problemNoInfo,
    studioTooOld => S.current.problemStudioTooOld(detail),
    codeMismatch => S.current.problemCodeMismatch,
    noName => S.current.problemNoName,
    noAnswer => S.current.problemNoAnswer(why?.words ?? detail),
    noCa => S.current.problemNoCa,
  };
}

/// Why a gateway's `/api/info` gave nothing, said in the row's note.
final class AnswerWhy extends Equatable {
  const AnswerWhy.timedOut() : this._(_Why.timedOut);
  const AnswerWhy.notGateway() : this._(_Why.notGateway);

  /// The field at [path] of its answer is not what belongs there.
  const AnswerWhy.wrongShape(String path) : this._(_Why.wrongShape, text: path);

  /// Cloudflare Access asks for a service token, or refused the kept one.
  const AnswerWhy.access() : this._(_Why.access);
  const AnswerWhy.accessRefused() : this._(_Why.accessRefused);
  const AnswerWhy.http(int code) : this._(_Why.http, code: code);
  const AnswerWhy.untrusted() : this._(_Why.untrusted);

  /// The connection was refused [ms] milliseconds after it was tried.
  const AnswerWhy.refusedAfter(int ms) : this._(_Why.refusedAfter, code: ms);
  const AnswerWhy.noRoute() : this._(_Why.noRoute);

  /// Something else was thrown: the name of its type.
  const AnswerWhy.failed(String type) : this._(_Why.failed, text: type);

  /// The system's own words, as they came.
  const AnswerWhy.said(String text) : this._(_Why.said, text: text);

  const AnswerWhy._(
    this._kind, {
    this._text = '',
    this._code = 0,
  });

  final _Why _kind;
  final String _text;
  final int _code;

  String get words => switch (_kind) {
    _Why.timedOut => S.current.answerTimedOut,
    _Why.notGateway => S.current.answerNotGateway,
    _Why.wrongShape => S.current.answerWrongShape(_text),
    _Why.access => S.current.answerAccess,
    _Why.accessRefused => S.current.answerAccessRefused,
    _Why.http => S.current.answerHttp(_code),
    _Why.untrusted => S.current.answerUntrusted,
    // under a second in milliseconds, else in whole seconds
    _Why.refusedAfter => S.current.answerRefusedAfter(
      _code < 1000
          ? S.current.answerMs(_code)
          : S.current.answerSeconds(_code ~/ 1000),
    ),
    _Why.noRoute => S.current.answerNoRoute,
    _Why.failed => S.current.answerFailed(_text),
    _Why.said => _text,
  };

  @override
  List<Object?> get props => [_kind, _text, _code];
}

enum _Why {
  timedOut,
  notGateway,
  wrongShape,
  access,
  accessRefused,
  http,
  untrusted,
  refusedAfter,
  noRoute,
  failed,
  said,
}

/// A found gateway's row.
final class FoundRowData extends Equatable {
  const FoundRowData({
    required this.site,
    required this.tags,
    required this.up,
    required this.host,
    required this.ca,
    required this.seen,
    this.standbyHost,
    this.version,
    this.problem,
    this.detail = '',
    this.why,
    this.selected = false,
    this.enabled = true,
  });

  final String site;
  final List<FoundTagKind> tags;

  /// The sites it is a downstream of.
  final List<String> up;
  final String host;
  final String? standbyHost;
  final String? version;
  final FoundCa ca;
  final FoundProblemKind? problem;
  final String detail;

  /// Why there was no answer, when that is the [problem].
  final AnswerWhy? why;

  /// How long ago it was last seen, in whole seconds.
  final Duration seen;
  final bool selected;
  final bool enabled;

  /// A CA not known here.
  bool get fresh => tags.contains(FoundTagKind.fresh);

  @override
  List<Object?> get props => [
    site,
    tags,
    up,
    host,
    standbyHost,
    version,
    ca,
    problem,
    detail,
    why,
    seen,
    selected,
    enabled,
  ];
}

/// What is wrong with the range to probe.
enum RangeProblem {
  badText,
  badPart,
  badPrefix,
  tooBig;

  String get text => switch (this) {
    badText => S.current.rangeBadText,
    badPart => S.current.rangeBadPart,
    badPrefix => S.current.rangeBadPrefix,
    tooBig => S.current.rangeTooBig,
  };
}

/// Where Studio asks for the local network permission.
enum NetworkPermission {
  mac,
  ios,
  other;

  String get text => switch (this) {
    mac => S.current.whyPermissionMac,
    ios => S.current.whyPermissionIos,
    other => S.current.whyPermission,
  };
}

/// *Find on this network* (unlock-discover.md §4).
final class DiscoverData extends Equatable {
  const DiscoverData({
    required this.rows,
    required this.scanning,
    required this.probing,
    required this.ended,
    required this.range,
    required this.port,
    required this.permission,
    required this.settings,
    this.network,
    this.subnet,
    this.rangeProblem,
    this.portBad = false,
  });

  final List<FoundRowData> rows;
  final bool scanning;

  /// A range probe, not a browse.
  final bool probing;

  /// The search ended.
  final bool ended;

  /// The interface it looks on, `en0`; null when none is known.
  final String? network;

  /// The /24 around this computer.
  final String? subnet;

  /// The range and the port of *Probe a range*, as typed (or their
  /// defaults); their faults are said under them.
  final FieldVm<String?> range;
  final FieldVm<String?> port;
  final RangeProblem? rangeProblem;
  final bool portBad;
  final NetworkPermission permission;

  /// *Open settings* is offered (macOS, iOS).
  final bool settings;

  @override
  List<Object?> get props => [
    rows,
    scanning,
    probing,
    ended,
    network,
    subnet,
    range,
    port,
    rangeProblem,
    portBad,
    permission,
    settings,
  ];
}

/// Why a trust pinned nothing.
enum TrustRefused { noAnswer, changed, mismatch, chain }

/// The certificate check of a found gateway (unlock-discover.md §4).
final class TrustData extends Equatable {
  const TrustData({
    required this.site,
    required this.code,
    required this.host,
    this.refused,
    this.busy = false,
  });

  final String site;

  /// The CA code Studio computed from the CA's bytes, in groups of 4.
  final List<String> code;

  /// The host its certificate must name.
  final String host;
  final TrustRefused? refused;
  final bool busy;

  @override
  List<Object?> get props => [site, code, host, refused, busy];
}

/// What is wrong with the gateway field, as the field says it.
enum GatewayFieldError {
  empty,
  invalid,

  /// `user:password@` in the address: they have their own fields.
  credentials;

  String get label => switch (this) {
    empty => S.current.requiredField,
    invalid => S.current.invalidGatewayUrl,
    credentials => S.current.gatewayHasCredentials,
  };
}

/// A field that must hold a value (the user, the password): its words
/// when it is empty or blank, else null.
String? requiredFieldError(String? value) =>
    (value ?? '').trim().isEmpty ? S.current.requiredField : null;

/// Who may log in with a local account of the gateway (`/api/info`
/// `local`, company-signin.md §1).
enum LocalAccounts { everyone, adminsOnly, off }

/// One company sign-in in the browser (an OIDC method of the gateway).
final class SsoMethodData extends Equatable {
  const SsoMethodData({
    required this.id,
    required this.label,
    required this.icon,
    this.problem,
    this.busy = false,
    this.waiting = false,
    this.canReopen = false,
  });

  final String id;

  /// As the gateway names it (`Microsoft Entra ID`).
  final String label;
  final AppIcon icon;

  /// Why its last sign-in did not open a session.
  final SsoProblem? problem;

  /// Its sign-in runs (starting, or in the browser): a press starts no
  /// second one, and the idle lock offers to cancel it.
  final bool busy;

  /// The browser is open and the sign-in waits for it; [busy] without it
  /// is a sign-in that only starts.
  final bool waiting;

  /// There is an address to open again while it waits.
  final bool canReopen;

  @override
  List<Object?> get props => [
    id,
    label,
    icon,
    problem,
    busy,
    waiting,
    canReopen,
  ];
}

/// Why a browser sign-in ended without a session.
enum SsoProblem {
  /// `idp_unreachable`: the gateway cannot reach the provider; its button
  /// is off.
  idpDown,

  /// `sso_cancelled`.
  cancelled,

  /// `sso_refused`.
  refused,

  /// The gateway did not answer.
  noAnswer,
}

/// One company directory a password log-in can name (an LDAP method).
final class DirectoryData extends Equatable {
  const DirectoryData({required this.id, required this.label});

  final String id;

  /// As the gateway names it (`CORP`).
  final String label;

  @override
  List<Object?> get props => [id, label];
}

/// What the gateway said of a password it did not check or take, beyond
/// *wrong user or password* (company-signin.md §1, *Answers and their
/// screens*).
sealed class PasswordRefusal extends Equatable {
  const PasswordRefusal();
}

/// `directory_unreachable`: the notice over the form.
final class DirectoryDown extends PasswordRefusal {
  const DirectoryDown({required this.label, this.seconds});

  /// The directory, as the gateway names it.
  final String label;

  /// How long the gateway waited; null when it did not say.
  final int? seconds;

  @override
  List<Object?> get props => [label, seconds];
}

/// `local_not_allowed`.
final class LocalNotAllowed extends PasswordRefusal {
  const LocalNotAllowed();

  @override
  List<Object?> get props => [];
}

/// `account_disabled`.
final class AccountDisabled extends PasswordRefusal {
  const AccountDisabled();

  @override
  List<Object?> get props => [];
}

/// `name_clash`: [name] is a local account already.
final class NameClash extends PasswordRefusal {
  const NameClash(this.name);

  final String name;

  @override
  List<Object?> get props => [name];
}

/// The company sign-in of the gateway in the field (company-signin.md §1):
/// what `/api/info` offers and what the form shows of it. Null on the page
/// when the gateway offers none, and the form is that of `login.md`.
final class SignInData extends Equatable {
  const SignInData({
    required this.site,
    required this.sso,
    required this.directories,
    required this.local,
    this.directory,
    this.localOpen = false,
    this.refusal,
    this.newer = const IListConst([]),
  });

  /// The gateway as the page names it (`plant`).
  final String site;
  final IList<SsoMethodData> sso;
  final IList<DirectoryData> directories;
  final LocalAccounts local;

  /// The directory the form is open on: its id.
  final String? directory;

  /// The form is open on the gateway's own accounts. With neither, only
  /// the browser sign-in shows (board `SignInSsoOnly`).
  final bool localOpen;
  final PasswordRefusal? refusal;

  /// The labels of the methods of a kind this Studio does not know (a
  /// newer gateway's): named as not usable here, never offered.
  final IList<String> newer;

  @override
  List<Object?> get props => [
    site,
    sso,
    directories,
    local,
    directory,
    localOpen,
    refusal,
    newer,
  ];
}

/// A step of the browser sign-in (board `SignInWaiting`).
enum SsoWaitStep { browser, provider, session }

/// A sign-in that goes on in the system browser.
final class SsoWaitData extends Equatable {
  const SsoWaitData({
    required this.label,
    required this.site,
    required this.step,
    this.canReopen = true,
  });

  /// The provider, as the gateway names it.
  final String label;
  final String site;
  final SsoWaitStep step;

  /// There is an address to open again.
  final bool canReopen;

  @override
  List<Object?> get props => [label, site, step, canReopen];
}

/// Where the request for access of an account without a role stands.
enum NoRoleStage {
  /// Not asked yet.
  ask,

  /// Asked, and the answer is followed.
  asked,

  /// Asked seven days ago or more: *Ask again*.
  old,

  /// An administrator declined.
  declined,

  /// The answer could not be read several times: *Ask again* follows it
  /// again.
  lost,
}

/// An account the gateway knows and gave no role (boards `SignInNoRole`,
/// `SignInAsked`).
final class NoRoleData extends Equatable {
  const NoRoleData({
    required this.site,
    required this.account,
    required this.groups,
    required this.stage,
    this.method,
    this.askedAt,
    this.sameDay = true,
    this.declinedBy,
    this.busy = false,
  });

  final String site;

  /// The account's name; empty when the gateway did not say it.
  final String account;

  /// The label of the company sign-in used; null for a local account.
  final String? method;
  final IList<String> groups;
  final NoRoleStage stage;

  /// When the request was made, local time.
  final DateTime? askedAt;

  /// The request is of today: its time says enough.
  final bool sameDay;
  final String? declinedBy;

  /// A request is being sent.
  final bool busy;

  @override
  List<Object?> get props => [
    site,
    account,
    method,
    groups,
    stage,
    askedAt,
    sameDay,
    declinedBy,
    busy,
  ];
}
