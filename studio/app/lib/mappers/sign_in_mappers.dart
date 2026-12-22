import 'package:business/redux/login/actions/log_in_action.dart'
    show signInKindOf;
import 'package:business/redux/selectors.dart';
import 'package:business/wyrm/session.dart' show parseGateways;
import 'package:business/wyrm/sso.dart' show localMethod;
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/login_failure.dart';
import 'package:models/sign_in_method.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:models/sso_step.dart';
import 'package:ui/pages/log_in_data.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show AccessAsk, AccessAskState, AccessRequestState, LocalAccess, SsoPurpose;

import 'icon_mappers.dart';

// The company sign-in of the log-in page (company-signin.md §1) as `ui`
// draws it: one exhaustive switch per enum (studio-rules §3), and the
// state's own choice of the kind of account (`signInKindOf`), so the form
// and the request never name two methods.

/// A request for access this old may be made again.
const askAgainAfter = Duration(days: 7);

extension LocalAccessAccounts on LocalAccess {
  LocalAccounts get accounts => switch (this) {
    LocalAccess.on => .everyone,
    LocalAccess.adminsOnly => .adminsOnly,
    LocalAccess.off => .off,
    // A mode of a newer gateway: the way in stays, and the page claims
    // nothing about who may use it. The gateway refuses whom it does not
    // let in, and the page says so.
    LocalAccess.unknown => .everyone,
  };
}

extension SsoStepWait on SsoStep {
  SsoWaitStep get wait => switch (this) {
    SsoStep.browserOpened => .browser,
    SsoStep.waitingForIdp => .provider,
    SsoStep.session => .session,
  };
}

extension on LoginFailure {
  /// Why a browser sign-in ended, under its button; null for what a
  /// browser sign-in never ends with.
  SsoProblem? get sso => switch (this) {
    .idpUnreachable => .idpDown,
    .ssoCancelled => .cancelled,
    .ssoRefused => .refused,
    .unreachable => .noAnswer,
    .wrong ||
    .localNotAllowed ||
    .directoryUnreachable ||
    .accountDisabled ||
    .nameClash => null,
  };
}

/// The label of the method [id] among [methods]; null when the gateway no
/// longer offers it.
String? _label(IList<SignInMethod> methods, String? id) =>
    methods.where((m) => m.id == id).firstOrNull?.label;

/// The button of the OpenID Connect method [m], with what its last
/// attempt for [purpose] left (a failure) or is doing: busy from the start
/// until it ends, waiting while the browser is open.
SsoMethodData ssoMethodDataOf(
  Selectors r,
  SignInMethod m, {
  SsoPurpose purpose = SsoPurpose.login,
}) {
  final attempt = r.ssoAttempt;
  final mine = attempt.purpose == purpose && attempt.methodId == m.id;
  return SsoMethodData(
    id: m.id,
    label: m.label,
    icon: m.mark.icon,
    problem: mine ? attempt.failure?.sso : null,
    busy: mine && attempt.failure == null,
    waiting: mine && attempt.step != null,
    canReopen: mine && attempt.step != null && attempt.url != null,
  );
}

/// The button of the idle lock for an account of an OpenID Connect method
/// (`site.method`, from `/api/me`): a fresh sign-in of the same account
/// unlocks (`SsoPurpose.confirm`). Null for any other account, and when
/// the gateway no longer offers the method.
SsoMethodData? lockSsoOf(Selectors r) => switch (r.session.signInMethods
    .where((m) => m.id == r.site.method)
    .firstOrNull) {
  final m? when m.kind == SignInMethodKind.oidc => ssoMethodDataOf(
    r,
    m,
    purpose: SsoPurpose.confirm,
  ),
  _ => null,
};

/// The company sign-in the field's gateway offers, or null when it offers
/// none and the form is that of `login.md`.
SignInData? signInDataOf(Selectors r) {
  final methods = r.session.signInMethods;
  if (methods.isEmpty) {
    return null;
  }
  final directory = signInKindOf(r.state);
  final origin = parseGateways(
    r.state.login.gateway ?? '',
  ).firstOrNull?.origin;
  final picked =
      r.login.method ?? (origin == null ? null : r.session.lastKind[origin]);
  final facts = r.login.refusal;
  return SignInData(
    site: r.login.fieldLabel,
    sso: [
      for (final m in methods)
        if (m.kind == SignInMethodKind.oidc) ssoMethodDataOf(r, m),
    ].lock,
    directories: [
      for (final m in methods)
        if (m.kind == SignInMethodKind.ldap)
          DirectoryData(id: m.id, label: m.label),
    ].lock,
    local: r.session.localMode.accounts,
    directory: directory == localMethod ? null : directory,
    // Where the gateway has directories the state chooses; where it has
    // none the form opens by the link, or as it was left last time. With
    // no button either (every method is of a kind this Studio does not
    // know) there is no link: the form is open.
    localOpen: directory == null
        ? picked == localMethod ||
              !methods.any((m) => m.kind == SignInMethodKind.oidc)
        : directory == localMethod,
    newer: [
      for (final m in methods)
        if (m.kind == SignInMethodKind.unknown) m.label,
    ].lock,
    refusal: switch (r.login.failure) {
      .directoryUnreachable => DirectoryDown(
        label:
            facts?.label ?? _label(methods, r.login.method ?? directory) ?? '',
        seconds: facts?.timeoutS,
      ),
      .localNotAllowed => const LocalNotAllowed(),
      .accountDisabled => const AccountDisabled(),
      .nameClash => NameClash(facts?.name ?? r.login.user ?? ''),
      .wrong ||
      .unreachable ||
      .idpUnreachable ||
      .ssoCancelled ||
      .ssoRefused ||
      null => null,
    },
  );
}

/// The company sign-in the session on the field's gateway came from, as
/// the gateway names it; null for a local account.
String? signedInViaOf(Selectors r) {
  final origin = parseGateways(
    r.state.login.gateway ?? '',
  ).firstOrNull?.origin;
  return origin == null
      ? null
      : _label(r.session.signInMethods, r.session.lastKind[origin]);
}

/// The browser sign-in that is waiting (board `SignInWaiting`); null while
/// none is, or while one runs for a test of Access › Sign-in.
SsoWaitData? ssoWaitDataOf(Selectors r) {
  final attempt = r.ssoAttempt;
  final step = attempt.step;
  if (step == null || attempt.purpose != SsoPurpose.login) {
    return null;
  }
  return SsoWaitData(
    label: _label(r.session.signInMethods, attempt.methodId) ?? '',
    site: r.login.fieldLabel,
    step: r.waiting.finishSso ? .session : step.wait,
    canReopen: attempt.url != null,
  );
}

/// The account that signed in and has no role (boards `SignInNoRole`,
/// `SignInAsked`); null unless `session.noRole`.
NoRoleData? noRoleDataOf(Selectors r) {
  if (!r.session.noRole) {
    return null;
  }
  final ask = r.session.access;
  final at = switch (ask?.request?.at) {
    final seconds? => DateTime.fromMillisecondsSinceEpoch(
      seconds * Duration.millisecondsPerSecond,
    ),
    null => null,
  };
  final now = r.clock.now;
  return NoRoleData(
    site: r.login.fieldLabel,
    account: r.session.account ?? '',
    method: _label(r.session.signInMethods, r.session.accountMethod),
    groups: r.session.groups,
    stage: _stage(ask, at, now, lost: r.session.accessFailed),
    askedAt: at,
    sameDay:
        at == null ||
        (at.year == now.year && at.month == now.month && at.day == now.day),
    declinedBy: ask?.request?.answeredBy,
    busy: r.waiting.askAccess,
  );
}

NoRoleStage _stage(
  AccessAsk? ask,
  DateTime? at,
  DateTime now, {
  required bool lost,
}) {
  if (ask == null) {
    return lost ? .lost : .ask;
  }
  return switch (ask.state) {
    AccessAskState.declined => .declined,
    // `none` with a request: one too old to count, or one that ended.
    AccessAskState.none => switch (ask.request?.state) {
      null => lost ? .lost : .ask,
      AccessRequestState.declined => .declined,
      AccessRequestState.open ||
      AccessRequestState.given ||
      AccessRequestState.expired => .old,
    },
    AccessAskState.open || AccessAskState.given =>
      lost
          ? .lost
          : at != null && now.difference(at) >= askAgainAfter
          ? .old
          : .asked,
  };
}
