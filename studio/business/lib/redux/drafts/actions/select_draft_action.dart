import '../../app_state.dart';
import '../../common/action.dart';
import '../models/drafts_state.dart';
import 'draft_reads.dart';
import 'guards_drafts.dart';
import 'syncs_draft.dart';

/// Shows the draft [id] of the inbox: at once what it says, then what it
/// changes, as Studio's store or the broker has it now. With no [id]: the
/// draft on screen again, or the first one that waits.
///
/// Only a pick of [id] by the person's hand leaves Accept as it is; after
/// any other it waits a moment ([GuardsDrafts]).
class SelectDraftAction extends Action with ReadsDraftBase, SyncsDraft {
  /// The person picked [id]; null: the page opened.
  SelectDraftAction([this.id]) : _byHand = id != null;

  /// A client of Studio's MCP server shows [id].
  SelectDraftAction.shown(String this.id) : _byHand = false;

  final String? id;
  final bool _byHand;

  @override
  Action again() => switch (id) {
    final id? when !_byHand => SelectDraftAction.shown(id),
    _ => SelectDraftAction(id),
  };

  @override
  Future<AppState?> reduce() async {
    final draft = drafts.pick(id);
    if (draft == null) {
      return null;
    }
    dispatchSync(_Selected(draft.id, byHand: _byHand));
    final base = await baseOf(draft.draft);
    // another draft was picked while this one was read
    return followed(
      base == null || state.drafts.selected != draft.id
          ? null
          : state.copyWith.drafts(base: base),
    );
  }
}

class _Selected extends Action with GuardsDrafts {
  _Selected(this.id, {required this.byHand});

  final String id;
  final bool byHand;

  @override
  AppState? reduce() {
    deps.draftBridge.close();
    final d = state.drafts;
    return state.copyWith(
      drafts: DraftsState(
        inbox: d.inbox,
        next: d.next,
        selected: id,
        guard: byHand ? null : guard(),
      ),
    );
  }
}
