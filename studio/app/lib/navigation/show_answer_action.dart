import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/nodes/actions/select_answered_action.dart';
import 'package:models/workspace.dart';

import 'go_action.dart';

/// `Show` of an answered action in the review drawer ([id] of
/// `changes.reviewAnswered`), one intent: the rail on Explorer, then its
/// node selected with the action picked and the review closed
/// ([SelectAnsweredAction]), so the answer is on screen; this action ends
/// when the node's reads have answered.
class ShowAnswerAction extends Action {
  ShowAnswerAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    dispatchSync(GoAction.workspace(Workspace.explorer));
    await dispatchAndWait(SelectAnsweredAction(id));
    return null;
  }
}
