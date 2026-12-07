import '../../app_state.dart';
import '../../common/action.dart';
import '../../sign_in_admin/actions/load_sign_in_methods_action.dart';
import 'open_access_tab_action.dart';
import 'retrieve_access_action.dart';
import 'set_shown_action.dart';

/// Access comes on screen: it is marked shown (its 10 s read runs while it
/// is) and read. The mark changes nothing Access draws (`notify: false`);
/// the read notifies for what it changes. Changes no state itself.
class ShowAccessAction extends Action {
  @override
  Future<AppState?> reduce() async {
    dispatchSync(SetShownAction(true), notify: false);
    await dispatchAndWait(RetrieveAccessAction());
    // Sign-in, when Access comes back on that tab.
    if (signInShown(this)) {
      await dispatchAndWait(LoadSignInMethodsAction(quiet: true));
    }
    return null;
  }
}
