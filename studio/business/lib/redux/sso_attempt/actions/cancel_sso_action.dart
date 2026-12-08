import '../../app_state.dart';
import '../../common/action.dart';
import '../models/sso_attempt_state.dart';

/// *Cancel* of a browser sign-in (board `SignInSso`): the attempt is
/// forgotten, the return channel closes, and a return that still comes
/// (the person finished at the IdP after all) is ignored. Also clears a
/// failure the page showed.
class CancelSsoAction extends Action {
  @override
  Future<AppState?> reduce() async {
    deps.sso = null;
    await deps.ssoReturn.stop();
    return state.ssoAttempt == const SsoAttemptState()
        ? null
        : state.copyWith(ssoAttempt: const SsoAttemptState());
  }
}
