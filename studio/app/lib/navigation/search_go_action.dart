import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/site/actions/switch_site_action.dart';
import 'package:ui/shell/studio_frame.dart';

import '../mappers/shell_mappers.dart';
import 'explore_action.dart';
import 'go_action.dart';
import 'show_answer_action.dart';

/// Goes where a [pick] of the shell says: the search palette's (a workspace
/// of the rail, a site to view, a node shown in Explorer), or the review
/// drawer's `Show` of an answer. One intent, one dispatch.
class SearchGoAction extends Action {
  SearchGoAction(this.pick);

  final SearchPick pick;

  @override
  Future<AppState?> reduce() async {
    await dispatchAndWait(switch (pick) {
      PickWorkspace(:final tab) => GoAction.workspace(tab.workspace),
      PickSite(:final site) => SwitchSiteAction(site),
      PickKey(:final key) => ExploreAction(key),
      PickAnswer(:final id) => ShowAnswerAction(id),
    });
    return null;
  }
}
