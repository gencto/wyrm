import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/sso_step.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/session.dart';
import '../../../wyrm/sso.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../device/actions/offer_device_action.dart';
import '../../login/actions/log_in_action.dart';
import '../models/sso_attempt_state.dart';
import 'set_sso_progress_action.dart';
import 'start_sso_action.dart';

/// The browser came back (the `wyrm-studio://sso` link, or the loopback
/// request): [returned] is exchanged with the verifier for the session
/// (`POST /api/sso/exchange`), and Studio goes on exactly as after a
/// password log-in (`signedInState`): with a role the token is written,
/// the field's user becomes the account the gateway named, and the offer
/// of a device key follows as after a password log-in
/// (`OfferDeviceAction`, company-signin.md §1 *Welcome*); without a role
/// the session is kept and the no-role screen shows. The page enters
/// Studio once this action ended and no offer waits.
///
/// A [SsoPurpose.confirm] return is the idle lock's button
/// `Continue with <method>` of an OpenID Connect account
/// (`POST /api/sso/exchange` answers `confirmed`): the gateway checked
/// that the IdP signed in the
/// session's own account again, so the lock opens on the same session,
/// as the password does (`UnlockWithPasswordAction`).
///
/// A return whose attempt is not the one in flight is ignored: a link
/// that came after Cancel, after a new start, or from somewhere else. So
/// is the answer of an exchange that was cancelled while it ran.
class FinishSsoAction extends Action with WaitingAction {
  FinishSsoAction(this.returned);

  final SsoReturned returned;

  @override
  Future<AppState?> reduce() async {
    final flight = deps.sso;
    final shown = state.ssoAttempt;
    if (flight == null ||
        shown.attempt != returned.attempt ||
        shown.step == SsoStep.session) {
      return null;
    }
    dispatchSync(
      SetSsoProgressAction(shown.copyWith(step: SsoStep.session)),
    );
    await deps.ssoReturn.stop();

    final gateway = flight.gateway;
    final confirm = gateway == null && shown.purpose == SsoPurpose.confirm;
    final SignedIn? signedIn;
    SsoTest? test;
    try {
      if (confirm) {
        final signIn = deps.session?.signIn;
        if (signIn == null) {
          // logged out while the browser was open: nothing to unlock
          deps.sso = null;
          dispatchSync(SetSsoProgressAction(const SsoAttemptState()));
          return null;
        }
        await signIn.ssoConfirm(
          attempt: returned.attempt,
          code: returned.code,
          verifier: flight.pkce.verifier,
        );
        signedIn = null;
      } else if (gateway == null) {
        test = await deps.session?.signIn.ssoTestResult(
          attempt: returned.attempt,
          code: returned.code,
          verifier: flight.pkce.verifier,
        );
        signedIn = null;
      } else {
        signedIn = await deps.login.ssoOpen(
          gateway,
          attempt: returned.attempt,
          code: returned.code,
          verifier: flight.pkce.verifier,
        );
      }
    } on Object catch (e) {
      if (!identical(deps.sso, flight)) {
        return null;
      }
      deps.sso = null;
      dispatchSync(SetSsoProgressAction(ssoFailed(shown, e)));
      throw ssoError(e, gateway?.text).withDialog(false);
    }
    if (!identical(deps.sso, flight)) {
      // Cancelled while the gateway answered: its session is not used.
      await switch (signedIn) {
        SignedInSession(:final session) => session.close(),
        SignedInNoRole(:final session) => session.close(),
        null => Future<void>.value(),
      };
      return null;
    }
    deps.sso = null;
    if (confirm) {
      if (!state.device.locked) {
        return state.copyWith(ssoAttempt: const SsoAttemptState());
      }
      deps.idleLock.arm(Duration(minutes: state.device.lockAfter));
      return state.copyWith(
        ssoAttempt: const SsoAttemptState(),
        device: state.device.copyWith(locked: false, lockError: null),
      );
    }
    if (signedIn == null || gateway == null) {
      // *Sign in as you to test*: what the IdP said, and no session.
      return state.copyWith(
        ssoAttempt: const SsoAttemptState(),
        signInAdmin: state.signInAdmin.copyWith(
          ssoTest: test,
          testOf: shown.methodId,
          test: null,
        ),
      );
    }
    final opened = await signedInState(
      this,
      signedIn,
      // the gateway names the account (`/api/me`)
      user: '',
      gateway: gateway,
      method: shown.methodId ?? '',
    );
    final account = opened.session.token == null
        ? null
        : opened.site.user?.replaceFirst('user:', '');
    dispatchSync(
      _Opened(
        opened.copyWith(
          ssoAttempt: const SsoAttemptState(),
          login: opened.login.copyWith(
            user: account ?? opened.login.user,
            password: null,
            step: 0,
            failure: null,
            reason: null,
            refusal: null,
            recent: switch (state.login.gateway) {
              final g? => remembered(opened.login.recent, g),
              null => opened.login.recent,
            },
            preload: 0,
            preloadLate: const IListConst([]),
          ),
        ),
      ),
    );
    if (account != null) {
      await dispatchAndWait(OfferDeviceAction());
    }
    return null;
  }
}

/// The state of the session the browser brought, before the offer.
class _Opened extends Action {
  _Opened(this.next);

  final AppState next;

  @override
  AppState reduce() => next;
}
