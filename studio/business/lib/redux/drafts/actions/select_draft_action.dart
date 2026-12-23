import 'package:models/draft_state.dart';

import '../../../wyrm/drafts/apply_draft.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/drafts_state.dart';
import 'accept_draft_action.dart';
import 'draft_reads.dart';
import 'expire_drafts_action.dart';
import 'guards_drafts.dart';
import 'keep_drafts_action.dart';
import 'put_draft_action.dart';
import 'syncs_draft.dart';

/// Shows the draft [id] of the inbox: at once what it says, then what it
/// changes, as Studio's store or the broker has it now. With no [id]: the
/// draft on screen again, or the first one that waits.
///
/// Only a pick of [id] by the person's hand leaves Accept as it is; after
/// any other it waits a moment ([GuardsDrafts]).
class SelectDraftAction extends Action
    with ReadsDraftBase, SyncsDraft, ExpiresDrafts {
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
    final dropped = dropExpired();
    final draft = drafts.pick(id);
    if (draft == null) {
      if (dropped) {
        await dispatchAndWait(KeepDraftsAction(const {}), notify: false);
      }
      return null;
    }
    // The person's hand picked [id] and no other: when that one is gone
    // and another is shown instead, Accept waits as after any other show.
    dispatchSync(_Selected(draft.id, byHand: _byHand && draft.id == id));
    if (dropped) {
      await dispatchAndWait(KeepDraftsAction(const {}), notify: false);
    }
    await _settleHalfAccepted();
    final base = await baseOf(draft.draft);
    // another draft was picked while this one was read
    return followed(
      base == null || state.drafts.selected != draft.id
          ? null
          : state.copyWith.drafts(base: base),
    );
  }

  /// A stop between the two writes of Accept (the project, then the inbox)
  /// left a draft that waits and holds what it was about to write. Its
  /// project says which it is: accepted, with its Undo, or waiting as
  /// before. Not while an Accept runs: that one is in between by itself.
  Future<void> _settleHalfAccepted() async {
    if (waiting.on<AcceptDraftAction>()) {
      return;
    }
    final changed = <String>{};
    for (final d in state.drafts.inbox) {
      final applied = d.applied;
      if (d.state != DraftState.waiting || applied == null) {
        continue;
      }
      final now = await projectNow(applied.project);
      final held = drafts.byId(d.id, DraftState.waiting);
      if (held == null || held.applied == null) {
        continue;
      }
      dispatchSync(PutDraftAction(settledOf(held, now)), notify: false);
      changed.add(d.id);
    }
    if (changed.isNotEmpty) {
      await dispatchAndWait(KeepDraftsAction(changed), notify: false);
    }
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
