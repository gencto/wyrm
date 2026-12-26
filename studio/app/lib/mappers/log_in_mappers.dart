import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/login/models/login_state.dart';
import 'package:business/redux/sso_attempt/actions/cancel_sso_action.dart';
import 'package:business/redux/sso_attempt/actions/open_sso_again_action.dart';
import 'package:business/redux/sso_attempt/actions/start_sso_action.dart';
import 'package:business/wyrm/discovery.dart' show FoundTag, RangeFault;
import 'package:business/wyrm/log_in_page.dart';
import 'package:flutter/foundation.dart' show ValueChanged;
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/found_problem.dart';
import 'package:models/gateway_field_problem.dart';
import 'package:models/host_platform.dart';
import 'package:models/lock_error.dart';
import 'package:models/preload_step.dart';
import 'package:models/refusal_code.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:models/step_up_error.dart';
import 'package:models/step_up_line.dart';
import 'package:models/trust_refusal.dart';
import 'package:models/unlock_fallback.dart';
import 'package:models/unlock_refusal.dart';
import 'package:models/unlock_stage.dart';
import 'package:ui/alerts/access_token_card.dart';
import 'package:ui/indicators/refusal_reason.dart';
import 'package:ui/models/gateway_note.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/models/value_changed.dart';
import 'package:ui/overlays/lock_screen.dart';
import 'package:ui/overlays/step_up_dialog.dart';
import 'package:ui/overlays/step_up_screen.dart';
import 'package:ui/pages/log_in_data.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm, SsoPurpose;

import '../common/studio_version.dart';
import '../navigation/open_network_settings_action.dart';
import 'device_mappers.dart';
import 'shell_mappers.dart';
import 'sign_in_mappers.dart';

// The log-in page's, the lock's and the step-up's domain values as `ui`
// draws them: one exhaustive switch per enum or union (studio-rules §3). A
// new domain value is a compile error here, not a silent default on a
// screen.

/// A step of the preload as the welcome lists it.
extension PreloadStepWelcome on PreloadStep {
  WelcomeStep get welcome => switch (this) {
    PreloadStep.tree => .tree,
    PreloadStep.flows => .flows,
    PreloadStep.blocks => .blocks,
    PreloadStep.links => .links,
    PreloadStep.sites => .sites,
  };
}

extension GatewayReachLogIn on GatewayReach {
  LogInReach get reach => switch (this) {
    GatewayReach.unknown => .unknown,
    GatewayReach.answered => .answered,
    GatewayReach.down => .down,
  };
}

extension LoginUnreachable on LoginState {
  /// The page's *could not reach* card: the gateway as its address says
  /// it (as typed while it is none), why, and the standby; null unless
  /// the log-in could not reach the gateway.
  UnreachableData? get unreachable {
    final field = GatewayField.of(gateway);
    return failure == .unreachable
        ? UnreachableData(
            gateway: field.mainAddress?.text ?? field.main,
            reason: reason?.view,
            standby: field.standbyHost,
          )
        : null;
  }
}

extension AccessTokenAskNote on AccessTokenAsk {
  AccessTokenNote get note => switch (this) {
    AccessTokenAsk.token => .none,
    AccessTokenAsk.refused => .refused,
    AccessTokenAsk.invalid => .invalid,
  };
}

extension FieldStateTone on FieldState {
  /// The field's dot.
  Tone get tone => switch (this) {
    FieldState.trustPending || FieldState.accessAsked => Tone.warn,
    FieldState.down => Tone.bad,
    FieldState.unknown => Tone.neutral,
    FieldState.answered => Tone.good,
  };
}

extension FieldNoteLine on FieldNote {
  GatewayNote get note => switch (this) {
    FieldAnswered(:final label, :final ms) => GatewayNote.answered(label, ms),
    FieldNoAnswer(:final label) => GatewayNote.noAnswer(label),
    FieldPicked(:final site, withStandby: false) => GatewayNote.picked(site),
    FieldPicked(:final site, withStandby: true) =>
      GatewayNote.pickedWithStandby(site),
    FieldEmpty() => const GatewayNote.typeOrFind(),
  };
}

extension RecentGatewayChip on RecentGateway {
  RecentGatewayData get chip => RecentGatewayData(
    text: text,
    label: label,
    reach: reach.reach,
    current: current,
  );
}

extension TlsLineNote on TlsLine {
  TlsNote get note => switch (this) {
    TlsNotTrusted(:final site) => TlsNote.notTrusted(site),
    TlsPinned(:final site) => TlsNote.pinned(site),
    TlsCertificate(:final site) => TlsNote.certificate(site),
  };
}

extension UnlockStageForm on UnlockStage {
  /// The unlock form of this stage; null for the password form of
  /// login.md and for the offer.
  UnlockForm? get form => switch (this) {
    UnlockStage.unlock => .unlock,
    UnlockStage.checking => .checking,
    UnlockStage.fallback => .fallback,
    UnlockStage.changed => .changed,
    UnlockStage.signedOut => .signedOut,
    UnlockStage.noBiometrics => .noBiometrics,
    UnlockStage.none || UnlockStage.offer => null,
  };
}

extension UnlockRefusalWhy on UnlockRefusal {
  SignedOutWhy get why => switch (this) {
    UnlockRefusal.removed => .removed,
    UnlockRefusal.passwordChanged => .passwordChanged,
    UnlockRefusal.passwordDue => .passwordDue,
    UnlockRefusal.devicesOff => .devicesOff,
    UnlockRefusal.unknown => .unknown,
  };
}

extension UnlockFallbackWhy on UnlockFallback {
  FallbackWhy get why => switch (this) {
    UnlockFallback.lockedOut => .lockedOut,
    UnlockFallback.notOpened => .notOpened,
  };
}

extension FoundTagKindOf on FoundTag {
  FoundTagKind get kind => switch (this) {
    FoundTag.usedBefore => .usedBefore,
    FoundTag.activeStandby => .activeStandby,
    FoundTag.downstream => .downstream,
    FoundTag.fresh => .fresh,
    FoundTag.plainHttp => .plainHttp,
  };
}

extension FoundKnownCa on FoundKnown {
  FoundCa get ca => switch (this) {
    FoundPlain() => const FoundCa.plain(),
    FoundPinned(:final site) => FoundCa.pinned(site),
    FoundTrusted() => const FoundCa.trusted(),
    FoundKnownAs(:final site) => FoundCa.knownAs(site),
    FoundFresh() => const FoundCa.fresh(),
  };
}

extension FoundProblemKindOf on FoundProblem {
  FoundProblemKind get kind => switch (this) {
    FoundProblem.plainHttp => .plainHttp,
    FoundProblem.noInfo => .noInfo,
    FoundProblem.studioTooOld => .studioTooOld,
    FoundProblem.codeMismatch => .codeMismatch,
    FoundProblem.noName => .noName,
    FoundProblem.noAnswer => .noAnswer,
    FoundProblem.noCa => .noCa,
  };
}

extension AnswerFaultView on AnswerFault {
  /// Why `/api/info` gave nothing, as the row's note says it.
  AnswerWhy get view => switch (this) {
    AnswerFaultTimedOut() => const AnswerWhy.timedOut(),
    AnswerFaultNotGateway() => const AnswerWhy.notGateway(),
    AnswerFaultWrongShape(:final path) => AnswerWhy.wrongShape(path),
    AnswerFaultAccess(ask: .token || .invalid) => const AnswerWhy.access(),
    AnswerFaultAccess(ask: .refused) => const AnswerWhy.accessRefused(),
    AnswerFaultHttp(:final code) => AnswerWhy.http(code),
    AnswerFaultUntrusted() => const AnswerWhy.untrusted(),
    AnswerFaultRefusedAfter(:final ms) => AnswerWhy.refusedAfter(ms),
    AnswerFaultNoRoute() => const AnswerWhy.noRoute(),
    AnswerFaultFailed(:final type) => AnswerWhy.failed(type),
    AnswerFaultSaid(:final text) => AnswerWhy.said(text),
  };
}

extension FoundRowLine on FoundRow {
  FoundRowData get line => FoundRowData(
    site: site,
    tags: [for (final t in tags) t.kind],
    up: up,
    host: host,
    standbyHost: standbyHost,
    version: version,
    ca: known.ca,
    problem: problem?.kind,
    detail: detail,
    why: why?.view,
    seen: seen,
    selected: selected,
    enabled: enabled,
  );
}

extension RangeFaultProblem on RangeFault {
  RangeProblem get problem => switch (this) {
    RangeFault.badText => .badText,
    RangeFault.badPart => .badPart,
    RangeFault.badPrefix => .badPrefix,
    RangeFault.tooBig => .tooBig,
  };
}

extension HostPlatformPermission on HostPlatform {
  /// Where the person lets Studio see the local network.
  NetworkPermission get permission => switch (this) {
    HostPlatform.macos => .mac,
    HostPlatform.ios => .ios,
    HostPlatform.windows ||
    HostPlatform.android ||
    HostPlatform.linux ||
    HostPlatform.web => .other,
  };
}

extension TrustRefusalCard on TrustRefusal {
  TrustRefused get refused => switch (this) {
    TrustRefusal.noAnswer => .noAnswer,
    TrustRefusal.changed => .changed,
    TrustRefusal.mismatch => .mismatch,
    TrustRefusal.chain => .chain,
  };
}

extension RefusalCodeReason on RefusalCode {
  RefusalReason get reason => switch (this) {
    RefusalCode.deviceRemoved => .deviceRemoved,
    RefusalCode.passwordChanged => .passwordChanged,
    RefusalCode.passwordDue => .passwordDue,
    RefusalCode.devicesOff => .devicesOff,
    RefusalCode.confirmRequired => .confirmRequired,
    RefusalCode.passwordRequired => .passwordRequired,
    RefusalCode.tooManyDevices => .tooManyDevices,
    RefusalCode.badPassword => .badPassword,
  };
}

/// The action of a [tap] on the lock's company sign-in: the method's
/// button is a fresh sign-in of the same account (`confirm`), the links
/// act on the one that waits for the browser.
Action lockSsoActionOf(LockSsoTap tap) => switch (tap) {
  LockSsoStart(:final id) => StartSsoAction(id, purpose: SsoPurpose.confirm),
  LockSsoAgain() => OpenSsoAgainAction(),
  LockSsoCancel() => CancelSsoAction(),
};

/// The idle lock as [r] reads it (board `UnlockLock`); null while Studio
/// is not locked. An account of an OpenID Connect method gets its button
/// in place of the password ([lockSsoOf]).
LockScreenVm? lockScreenOf(Selectors r) => r.device.locked
    ? LockScreenVm(
        user: r.login.formUser,
        site: r.site.name ?? '',
        lockAfter: r.device.lockAfter,
        method: r.device.kind.method,
        kept: r.changes.view.length,
        problem: r.device.lockError?.problem,
        checking: r.waiting.unlocking,
        passwordOnly: !r.device.keyUsable,
        sso: lockSsoOf(r),
      )
    : null;

extension LockErrorProblem on LockError {
  LockProblem get problem => switch (this) {
    LockErrorWrongPassword() => const LockProblem.wrongPassword(),
    LockErrorGateway(:final code) => LockProblem.refused(code.reason),
    LockErrorRefused(:final message) => LockProblem.said(message),
  };
}

extension StepUpErrorProblem on StepUpError {
  StepUpProblem get problem => switch (this) {
    StepUpWrongPassword() => const StepUpProblem.wrongPassword(),
    StepUpStopped() => const StepUpProblem.stopped(),
    StepUpKeyGone() => const StepUpProblem.keyGone(),
    StepUpGateway(:final code) => StepUpProblem.refused(code.reason),
    StepUpRefused(:final message) => StepUpProblem.said(message),
  };
}

extension StepUpLineDataOf on StepUpLine {
  /// One line of the step-up: its level's badge, what it does, its key.
  StepUpLineData get data =>
      StepUpLineData(level: level.badge, deed: deed.vm, key: key);
}

extension PermStepUpLevel on Perm {
  StepUpLevel get badge => switch (this) {
    Perm.none => .none,
    Perm.list => .list,
    Perm.read => .read,
    Perm.write => .write,
    Perm.config => .config,
  };
}

/// The unlock form [form] of the log-in page as [r] reads it (boards
/// `Unlock`, `UnlockFallback`, `UnlockChanged`, `UnlockSignedOut`,
/// `UnlockLinux`).
UnlockData unlockDataOf(Selectors r, UnlockForm form, HostPlatform platform) {
  final field = r.login.field;
  // how the key's account signs in, while the gateway still offers it
  final method = r.session.signInMethods
      .where((m) => m.id == r.device.keyMethod)
      .firstOrNull;
  return UnlockData(
    via: method?.label,
    sso: method?.kind == SignInMethodKind.oidc
        ? ssoMethodDataOf(r, method!)
        : null,
    form: form,
    fallback: r.device.fallback?.why,
    signedOut: r.device.refusal?.why,
    method: r.device.kind.method,
    os: platform.os,
    linux: platform == .linux,
    site: r.login.keySite,
    user: r.login.formUser,
    role: r.device.keyRole,
    host: field.mainHost,
    withStandby: field.standbyUri != null,
    down: r.login.down,
    passwordEveryDays: r.fullSignInEveryDays(r.device.keyMethod),
    lastUsed: r.device.lastUsedAt,
    keyShown: r.device.keyShown,
    keyAdded: r.device.keyAddedAt,
    tlsSite: r.login.keyTlsSite,
    reEnable: r.device.offersReEnable,
    version: studioVersion,
  );
}

extension GatewayFieldProblemUi on GatewayFieldProblem {
  GatewayFieldError get ui => switch (this) {
    GatewayFieldProblem.empty => .empty,
    GatewayFieldProblem.invalid => .invalid,
    GatewayFieldProblem.credentials => .credentials,
  };
}

/// What is known while the tree opens (login.md §5), once a session is
/// there and the offer of a device key is not in its place.
WelcomeData? welcomeDataOf(Selectors r) =>
    r.session.isAvailable && r.device.stage != .offer
    ? WelcomeData(
        user: r.site.userName,
        site: r.site.name ?? '',
        otherSites: r.site.otherSites,
        role: r.site.role,
        links: r.nodes.linkCount,
        step: r.login.preload,
        late: r.login.preloadLate.toSet(),
        steps: [for (final p in r.login.preloadSteps) p.welcome],
        via: r.site.source ?? signedInViaOf(r),
        groupRoles: r.site.groupRoles.unlock,
        handRoles: [
          for (final h in r.site.handRoles)
            WelcomeHandRole(
              role: h.role,
              by: h.by,
              until: h.until == null
                  ? null
                  : DateTime.fromMillisecondsSinceEpoch(
                      h.until! * Duration.millisecondsPerSecond,
                    ),
            ),
        ],
      )
    : null;

/// The offer of a device key after a log-in (board `UnlockOffer`).
OfferData? offerDataOf(Selectors r, HostPlatform platform) =>
    r.session.isAvailable && r.device.stage == .offer
    ? OfferData(
        method: r.device.kind.method,
        os: platform.os,
        biometric: r.device.available,
        site: r.device.offerSite,
        user: r.site.userName,
        role: r.site.role ?? '',
        maxPerUser: r.device.maxPerUser,
        passwordEveryDays: r.fullSignInEveryDays(r.site.method),
        via: r.site.source,
        standbyHost: r.login.field.standbyUri?.host,
        busy: r.waiting.enableDevice,
      )
    : null;

/// The certificate check of a found gateway (unlock-discover.md §4).
TrustData? trustDataOf(Selectors r) => switch (r.discovery.pendingRow) {
  final row? => TrustData(
    site: row.site,
    code: r.discovery.pendingCode,
    host: r.discovery.pendingHost,
    refused: r.discovery.trustRefused?.refused,
    busy: r.waiting.trustGateway,
  ),
  null => null,
};

/// The unlock form while a device key is in play and no session is open;
/// a gateway that Cloudflare Access hides shows its card first.
UnlockData? unlockOf(Selectors r, HostPlatform platform) =>
    switch (r.device.stage.form) {
      final f? when !r.session.isAvailable && !r.login.accessBlocks =>
        unlockDataOf(r, f, platform),
      _ => null,
    };

/// The card of a gateway that Cloudflare Access hides (login.md §6); null
/// while none does.
AccessTokenCardVm? accessCardOf(Selectors r) => switch (r.login.accessAsked) {
  final a? => AccessTokenCardVm(
    host: a.host,
    note: a.ask.note,
    blocks: r.login.accessBlocks,
    busy: r.waiting.keepAccessToken || r.waiting.probeGateway,
  ),
  null => null,
};

/// *Find on this network* (unlock-discover.md §4): null while it is closed
/// or a picked row's CA waits for its check; else what the search found
/// at `clock.now`; [onRange] and [onPort] take what is typed in the probe,
/// and the system's network settings are offered where they can be opened.
DiscoverData? discoverDataOf(
  Selectors r,
  HostPlatform platform, {
  required ValueChanged<String?> onRange,
  required ValueChanged<String?> onPort,
}) {
  final discovery = r.discovery;
  if (!discovery.open || discovery.pendingRow != null) {
    return null;
  }
  return DiscoverData(
    rows: [for (final row in discovery.rowsAt(r.clock.now)) row.line],
    scanning: discovery.scanning,
    probing: discovery.probing,
    ended: discovery.ended,
    network: discovery.network,
    subnet: discovery.subnet,
    range: FieldVm(value: discovery.rangeText, onChanged: onRange),
    port: FieldVm(value: discovery.portText, onChanged: onPort),
    rangeProblem: discovery.rangeFault?.problem,
    portBad: discovery.probePort == null,
    permission: platform.permission,
    settings: OpenNetworkSettingsAction.pageOf(platform) != null,
  );
}
