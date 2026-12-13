import '../../../wyrm/sign_in.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Reads Access › Sign-in (`GET /api/sign-in/methods`,
/// `GET /api/access-requests`): the methods as stored (never a secret),
/// who may log in with a local account, and the access requests.
class LoadSignInMethodsAction extends Action with WaitingAction {
  /// [quiet]: the read after a save, whose own failure is the one shown.
  LoadSignInMethodsAction({super.quiet});

  @override
  Action again() => LoadSignInMethodsAction();

  @override
  Future<AppState?> reduce() => signInAdminRead(this);
}
