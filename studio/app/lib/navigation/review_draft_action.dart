import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';

import 'app_router.dart';
import 'go_action.dart';

/// *Review* on the card of a draft in the conversation: the Draft screen,
/// on the draft [id].
class ReviewDraftAction extends Action {
  ReviewDraftAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final read = dispatchAndWait(SelectDraftAction(id));
    dispatchSync(GoAction.push(const DraftsRoute()), notify: false);
    await read;
    return null;
  }
}
