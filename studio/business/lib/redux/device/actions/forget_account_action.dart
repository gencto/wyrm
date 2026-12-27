import 'package:models/unlock_stage.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// `Log in another way`: every way to log in this broker allows, in place of
/// the unlock form. The key of the account stays; it is offered again
/// when that gateway and user are in the form at the next start.
class ForgetAccountAction extends Action {
  @override
  AppState reduce() => state.copyWith(
    device: state.device.copyWith(
      stage: UnlockStage.none,
      refusal: null,
      fallback: null,
      autoPrompted: true,
    ),
    login: state.login.copyWith(password: null, failure: null),
  );
}
