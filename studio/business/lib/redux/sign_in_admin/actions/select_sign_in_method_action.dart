import '../../app_state.dart';
import '../../common/action.dart';

/// Opens the method [id] in Access › Sign-in, or closes the open one
/// (null). What a test of another method found goes.
class SelectSignInMethodAction extends Action {
  SelectSignInMethodAction(this.id);

  final String? id;

  @override
  AppState? reduce() {
    final admin = state.signInAdmin;
    if (admin.selected == id) {
      return null;
    }
    final kept = admin.testOf == id;
    return state.copyWith(
      signInAdmin: admin.copyWith(
        selected: id,
        test: kept ? admin.test : null,
        ssoTest: kept ? admin.ssoTest : null,
        testOf: kept ? admin.testOf : null,
      ),
    );
  }
}
