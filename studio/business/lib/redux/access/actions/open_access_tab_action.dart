import 'package:models/access_tab.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm;

import '../../app_state.dart';
import '../../common/action.dart';
import '../../sign_in_admin/actions/load_sign_in_methods_action.dart';
import 'set_tab_action.dart';

/// A tab of Access is opened. Sign-in is read as it opens
/// (`LoadSignInMethodsAction`: the methods, who may use a local account,
/// the access requests); the other tabs draw what Access already read.
/// Changes no state itself.
class OpenAccessTabAction extends Action {
  OpenAccessTabAction(this.tab);

  final AccessTab tab;

  @override
  Future<AppState?> reduce() async {
    dispatchSync(SetTabAction(tab));
    if (signInShown(this)) {
      await dispatchAndWait(LoadSignInMethodsAction());
    }
    return null;
  }
}

/// Access › Sign-in is the tab of Access and the user may read it: an
/// administrator of the gateway (`config` on `sys`), nobody else.
bool signInShown(Action action) =>
    action.access.tab == AccessTab.signIn &&
    action.site.lacks(Perm.config, '${action.site.home}/sys') == null;
