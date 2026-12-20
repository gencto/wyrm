import 'package:models/site_pick.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'retrieve_output_tree_action.dart';
import 'rewatch_sites_action.dart';
import 'set_selected_peer_action.dart';

/// A node of the Sites map is picked: it is the one the inspector shows,
/// the keys Sites watches follow it, and the tree of an output is read
/// (its upstreams, what it offers, what it may reach). One intent: the
/// pick is shown at once, in one state; the read tells when it answers.
class PickSiteNodeAction extends Action {
  PickSiteNodeAction(this.pick);

  final SitePick pick;

  @override
  Future<AppState?> reduce() async {
    if (peers.sitePicked == pick) {
      return null;
    }
    dispatchSync(_Picked(pick));
    await dispatchAndWait(RetrieveOutputTreeAction());
    return null;
  }
}

/// The pick and the watch that follows it, told once (by its end).
class _Picked extends Action {
  _Picked(this.pick);

  final SitePick pick;

  @override
  AppState? reduce() {
    dispatchSync(SetSelectedPeerAction(pick), notify: false);
    dispatchSync(RewatchSitesAction(), notify: false);
    return null;
  }
}
