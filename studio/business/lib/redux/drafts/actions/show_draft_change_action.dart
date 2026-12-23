import 'package:models/draft_side.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'syncs_draft.dart';

/// The change [change] of the draft on screen, or the text [side] of it:
/// what is there now, or what the draft proposes.
class ShowDraftChangeAction extends Action with SyncsDraft {
  ShowDraftChangeAction({this.change, this.side});

  final int? change;
  final DraftSide? side;

  @override
  AppState? reduce() {
    final d = state.drafts;
    final next = d.copyWith(
      change: change ?? d.change,
      side: side ?? d.side,
      data: const .empty(),
    );
    return followed(next == d ? null : state.copyWith(drafts: next));
  }
}
