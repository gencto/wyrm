import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/links/actions/set_tab_action.dart';
import 'package:business/redux/site/actions/switch_site_action.dart';
import 'package:models/links_tab.dart';
import 'package:ui/pages/sites_page.dart';

import 'app_router.dart';
import 'explore_action.dart';
import 'go_action.dart';
import 'go_after_action.dart';

/// Where a link of Sites leads ([go]), at what is picked: Links at its tab,
/// the picked site's tree in Explorer (it becomes the site viewed), the
/// picked output's node in Explorer, or Add output (Add a link narrowed to
/// the outputs, ADR 0056). One intent, one dispatch.
class SitesGoAction extends Action {
  SitesGoAction(this.go);

  final SiteGo go;

  @override
  Future<AppState?> reduce() async {
    final name = peers.sitePicked.name;
    await dispatchAndWait(switch (go) {
      SiteGo.quarantine => GoAfterAction(const LinksRoute(), [
        SetTabAction(LinksTab.quarantine),
      ]),
      SiteGo.remote => GoAfterAction(const LinksRoute(), [
        SetTabAction(LinksTab.remote),
      ]),
      SiteGo.tree => GoAfterAction(const ExplorerRoute(), [
        SwitchSiteAction(name),
      ]),
      // an output's node is its path under `downstream` (ADR 0056)
      SiteGo.output => ExploreAction('${site.root}/downstream/$name'),
      SiteGo.addOutput => GoAction.push(LinkInstallRoute(output: true)),
    });
    return null;
  }
}
