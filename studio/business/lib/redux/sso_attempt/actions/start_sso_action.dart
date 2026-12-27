import 'package:models/answer_fault.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:models/login_failure.dart';
import 'package:models/sso_step.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/broker_addresses.dart';
import '../../../wyrm/device_keys.dart';
import '../../../wyrm/failures.dart';
import '../../../wyrm/sign_in.dart';
import '../../../wyrm/sso.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/sso_attempt_state.dart';
import 'set_sso_progress_action.dart';

/// A company sign-in in the system browser with the OIDC method
/// [methodId] (ADR 0060, RFC 8252; board `SignInSso`):
///
/// 1. a PKCE pair from the system's secure random source; the verifier
///    stays in `deps.sso`, never in the state;
/// 2. the return channel starts listening (`wyrm-studio://sso`, or a
///    loopback port on Windows and Linux) and names its address;
/// 3. `POST /api/sso/<id>/start` with the challenge → the address to open
///    and the attempt;
/// 4. the browser opens it (`ssoAttempt.step` = `browserOpened`, then
///    `waitingForIdp`); `ssoAttempt.url` stays for *Open the browser
///    again*.
///
/// A log-in names this computer's device key of the field's account, as a
/// password log-in does: the gateway then counts the sign-in as the one
/// `reauth_days` asks for (`password_due`, ADR 0060 §3.5).
///
/// From step 1 until it ends `ssoAttempt.methodId` names it, which is what
/// a screen draws as busy; *Cancel* (`CancelSsoAction`) ends it at any
/// step, and an answer that comes later does nothing.
///
/// The return finishes it (`FinishSsoAction`). [purpose] `test` is *Sign
/// in as you to test* of Access › Sign-in: the same steps on the session's
/// gateway, and no session starts. [purpose] `confirm` is the idle lock's
/// `Continue with <method>` of an OpenID Connect account: the same steps on
/// the session's gateway, and the return unlocks the same session.
///
/// A refusal (`idp_unreachable`, …) goes to `ssoAttempt.failure` with its
/// facts and opens no dialog: the page draws it.
class StartSsoAction extends Action with WaitingAction {
  StartSsoAction(this.methodId, {this.purpose = SsoPurpose.login});

  final String methodId;
  final SsoPurpose purpose;

  @override
  Future<AppState?> reduce() async {
    final test = purpose != SsoPurpose.login;
    final gateway = test
        ? null
        : answeredOf(
            brokerAddresses(login.gateway ?? '', login.known),
            login.probes,
          );
    final session = deps.session;
    if (test ? session == null : gateway == null) {
      return null;
    }
    final flight = deps.sso = SsoFlight(deps.newPkce(), gateway);
    final shown = SsoAttemptState(methodId: methodId, purpose: purpose);
    dispatchSync(SetSsoProgressAction(shown));

    final SsoStarted started;
    try {
      final returnTo = await deps.ssoReturn.listen();
      if (!identical(deps.sso, flight)) {
        // Cancelled before the gateway was asked.
        return null;
      }
      started = gateway == null
          ? await session!.signIn.ssoStart(
              methodId,
              purpose: purpose,
              returnTo: returnTo,
              challenge: flight.pkce.challenge,
            )
          : await deps.login.ssoStart(
              gateway,
              methodId,
              returnTo: returnTo,
              challenge: flight.pkce.challenge,
              device: await _deviceOf(),
            );
    } on Object catch (e) {
      if (!identical(deps.sso, flight)) {
        return null;
      }
      await deps.endSso();
      dispatchSync(SetSsoProgressAction(ssoFailed(shown, e)));
      throw ssoError(e, gateway?.text).withDialog(false);
    }
    // Cancelled, or started again, while the gateway answered.
    if (!identical(deps.sso, flight)) {
      return null;
    }
    final opened = shown.copyWith(
      attempt: started.attempt,
      url: started.url,
      step: SsoStep.browserOpened,
    );
    dispatchSync(SetSsoProgressAction(opened));
    await deps.webBrowser.open(Uri.parse(started.url));
    if (!identical(deps.sso, flight) ||
        state.ssoAttempt.step != SsoStep.browserOpened) {
      // Cancelled, or the return was quicker than the browser's answer.
      return null;
    }
    // Also when the browser did not open: the page offers the address
    // again.
    return state.copyWith(
      ssoAttempt: opened.copyWith(step: SsoStep.waitingForIdp),
    );
  }

  /// The device id of the field's account here, when its key can sign.
  Future<String?> _deviceOf() async {
    final account = accountOf(login.gateway, login.user);
    if (account == null) {
      return null;
    }
    final record = await deps.deviceRecords.read(account.origin, account.user);
    return record.usable ? record.deviceId : null;
  }
}

/// [shown] after the failure [thrown]: no step, and why — a typed refusal
/// of the gateway with its facts, else no answer.
SsoAttemptState ssoFailed(SsoAttemptState shown, Object thrown) {
  final refused = switch (thrown) {
    final WyrmException e => switch (LoginRefused.of(e)) {
      // a browser sign-in sends no password: what is no typed refusal is
      // the gateway not taking the attempt
      LoginRefused(failure: LoginFailure.wrong) => const LoginRefused(
        LoginFailure.ssoRefused,
      ),
      final typed => typed,
    },
    _ => const LoginRefused(LoginFailure.unreachable),
  };
  return shown.copyWith(
    attempt: null,
    url: null,
    step: null,
    failure: refused.failure,
    facts: refused.facts,
  );
}

/// The error of a browser sign-in that failed with [thrown] on [gateway].
StudioException ssoError(Object thrown, String? gateway) => switch (thrown) {
  final WyrmException e => StudioException.refused(
    e,
    call: const .deed(.logIn),
    thing: gateway,
  ),
  _ => StudioException.hinted(
    ErrorKind.reach,
    // what was thrown may say the URL it was asked on: its type only
    ErrorHint.noAnswer(AnswerFault.failed('${thrown.runtimeType}')),
    call: const .deed(.logIn),
    thing: gateway,
  ),
};
