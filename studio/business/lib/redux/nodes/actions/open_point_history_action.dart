import 'package:models/explorer_tab.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'retrieve_details_action.dart';
import 'retrieve_history_action.dart';
import 'set_tab_action.dart';
import 'show_point_action.dart';

/// Opens the history of the point [key] of the node on screen (the trend
/// icon of its row in the Points tab, docs/design/specs/explorer.md §3.5):
/// the point in the inspector and the History tab, in one state; then its
/// history and, when not read yet, its meta are read in parallel, and this
/// action ends when they have answered. The node on screen stays, so its
/// other points are not read again (`OpenTrendAction` selects a node).
class OpenPointHistoryAction extends Action {
  OpenPointHistoryAction(this.key);

  final String key;

  @override
  Future<AppState?> reduce() async {
    if (key == nodes.point && nodes.tab == ExplorerTab.history) {
      return null;
    }
    dispatchSync(ShowPointAction(key), notify: false);
    // the one state shown: the point and the tab
    dispatchSync(SetTabAction(ExplorerTab.history));
    await Future.wait([
      if (!nodes.detail.containsKey(key))
        dispatchAndWait(RetrieveDetailsAction([key])),
      dispatchAndWait(RetrieveHistoryAction(key)),
    ]);
    return null;
  }
}
