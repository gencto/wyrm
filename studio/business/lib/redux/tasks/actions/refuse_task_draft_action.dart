import 'package:models/refused_draft.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// The last draft of task [id] did not come into the inbox, and why; null:
/// it did, and what was wrong with the one before is over.
class RefuseTaskDraftAction extends Action {
  RefuseTaskDraftAction(this.id, this.refused);

  final String id;
  final RefusedDraft? refused;

  @override
  AppState? reduce() {
    final had = tasks.refusedDrafts;
    final now = switch (refused) {
      final r? => had.add(id, r),
      null => had.remove(id),
    };
    return now == had ? null : state.copyWith.tasks(refusedDrafts: now);
  }
}
