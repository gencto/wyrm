import '../../app_state.dart';
import '../../common/action.dart';
import '../models/drafts_state.dart';

/// The inbox leaves the screen: nothing of a draft is read any more.
class CloseDraftsAction extends Action {
  @override
  AppState? reduce() {
    deps.draftBridge.close();
    final d = state.drafts;
    return state.copyWith(
      drafts: DraftsState(inbox: d.inbox, next: d.next),
    );
  }
}
