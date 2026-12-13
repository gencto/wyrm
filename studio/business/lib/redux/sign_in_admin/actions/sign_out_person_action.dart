import '../../../wyrm/sign_in.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Sign out everywhere* for one person (`POST /api/users/<n>/sign-out`):
/// every session of [name] ends. One's own is
/// `SignOutEverywhereAction`.
class SignOutPersonAction extends Action with WaitingAction {
  SignOutPersonAction(this.name);

  final String name;

  @override
  Future<AppState?> reduce() async {
    await signInCall<void>(
      this,
      'sign-out',
      (c) => c.signOutUser(name),
      thing: name,
      write: true,
    );
    return null;
  }
}
