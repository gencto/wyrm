import 'package:models/explorer_tab.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'invoke_node_action.dart';
import 'select_node_action.dart';
import 'show_node_action.dart';

/// `Show` of an action the last apply ran that answered (the review
/// drawer, `changes.answered`; [id] is its `InvokeNodeAction.resultId`):
/// its node is selected in Explorer on the Actions tab with the action
/// picked, so its answer is on screen under the action cards, and the
/// review closes. A point is shown as a selection shows it: its parent with
/// the point in the inspector, the action being the point's. Shown at once,
/// in one state; then the node is read as a selection reads it, and this
/// action ends with those reads.
///
/// Nothing when the answer is not listed anymore.
class SelectAnsweredAction extends Action {
  SelectAnsweredAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final a = changes.answered
        .where((a) => InvokeNodeAction.resultId(a.key, a.action) == id)
        .firstOrNull;
    if (a == null) {
      return null;
    }
    final before = nodes.selectedNode;
    // shown with the tab and the action, in the state of [_Picked]
    dispatchSync(ShowNodeAction(a.key), notify: false);
    dispatchSync(_Picked(a.key, a.action));
    await Future.wait([
      for (final r in SelectNodeAction.readsOf(state, a.key, before: before))
        dispatchAndWait(r),
    ]);
    return null;
  }
}

/// The Actions tab with [action] of [key] picked, and the review closed.
class _Picked extends Action {
  _Picked(this.key, this.action);

  final String key;
  final String action;

  @override
  AppState reduce() => state.copyWith
      .nodes(
        tab: ExplorerTab.actions,
        action: action,
        // of a point: its parent is the node selected ([ShowNodeAction])
        actionPoint: key == nodes.selectedNode ? null : key,
      )
      .copyWith
      .changes(open: false);
}
