import '../../app_state.dart';
import '../../common/action.dart';
import '../models/sso_attempt_state.dart';

/// Moves the browser sign-in on: the whole of `ssoAttempt` as it is now
/// (the method, the step, the address to open again), shown at once while
/// the action that runs the sign-in waits for its next answer.
class SetSsoProgressAction extends Action {
  SetSsoProgressAction(this.attempt);

  final SsoAttemptState attempt;

  @override
  AppState? reduce() =>
      state.ssoAttempt == attempt ? null : state.copyWith(ssoAttempt: attempt);
}
