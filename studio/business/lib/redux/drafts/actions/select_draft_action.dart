import '../../app_state.dart';
import '../../common/action.dart';
import '../models/drafts_state.dart';
import 'draft_reads.dart';
import 'syncs_draft.dart';

/// Shows the draft [id] of the inbox: at once what it says, then what it
/// changes, as Studio's store or the broker has it now. With no [id]: the
/// draft on screen again, or the first one that waits.
class SelectDraftAction extends Action with ReadsDraftBase, SyncsDraft {
  SelectDraftAction([this.id]);

  final String? id;

  @override
  Action again() => SelectDraftAction(id);

  @override
  Future<AppState?> reduce() async {
    final draft = drafts.pick(id);
    if (draft == null) {
      return null;
    }
    dispatchSync(_Selected(draft.id));
    final base = await baseOf(draft.draft);
    // another draft was picked while this one was read
    return followed(
      base == null || state.drafts.selected != draft.id
          ? null
          : state.copyWith.drafts(base: base),
    );
  }
}

class _Selected extends Action {
  _Selected(this.id);

  final String id;

  @override
  AppState? reduce() {
    deps.draftBridge.close();
    final d = state.drafts;
    return state.copyWith(
      drafts: DraftsState(inbox: d.inbox, next: d.next, selected: id),
    );
  }
}
