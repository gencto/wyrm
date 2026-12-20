import 'package:models/workspace.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import '../../links/actions/retrieve_links_action.dart';
import '../../quarantine/actions/retrieve_quarantine_action.dart';
import 'retrieve_output_tree_action.dart';
import 'retrieve_peers_action.dart';
import 'rewatch_sites_action.dart';

/// Sites comes on screen: it watches the values it shows
/// (`peers.sitesKeys`, kept in `peers.watching` so `HideSitesAction` lets
/// go of the very same keys) and reads the links, the quarantine and the
/// peers, in that order (the peers' devices are the external links), then
/// the tree of the output picked, when one is.
///
/// Rebuilds, decided: the watch changes nothing Sites draws before the
/// values come (`notify: false`); each read notifies for what it changes.
/// Changes no state itself.
class ShowSitesAction extends Action {
  @override
  Future<AppState?> reduce() async {
    // a workspace the role does not reach is not in the rail and asks
    // nothing (ADR 0062)
    if (!site.showsWorkspace(Workspace.sites)) {
      return null;
    }
    dispatchSync(RewatchSitesAction(start: true), notify: false);
    await dispatchAndWait(RetrieveLinksAction());
    await dispatchAndWait(RetrieveQuarantineAction());
    await dispatchAndWait(RetrievePeersAction());
    await dispatchAndWait(RetrieveOutputTreeAction());
    return null;
  }
}
