import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/sign_in.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Who may log in with a local account (`PUT /api/sign-in/local`): on,
/// administrators only, or off; null goes back to what `wyrmd.json5`
/// says. The gateway refuses `off` while no LDAP method reaches an admin
/// role. What it keeps is read back.
class SetLocalModeAction extends Action with WaitingAction {
  SetLocalModeAction(this.mode);

  final LocalMode? mode;

  @override
  Future<AppState?> reduce() async {
    await signInCall<void>(
      this,
      'sign-in/local',
      (c) => c.setLocalMode(mode),
      write: true,
    );
    final read = await signInAdminRead(this);
    // The log-in page of this gateway follows it at once.
    return read.copyWith.session(
      localMode: LocalAccess.ofMode(read.signInAdmin.local),
    );
  }
}
