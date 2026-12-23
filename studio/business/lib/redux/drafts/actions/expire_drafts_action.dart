import '../../../wyrm/drafts/inbox.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'keep_drafts_action.dart';

/// Drops the drafts the inbox keeps no longer (older than [draftKept], or
/// settled ones past [maxSettledDrafts]), from the state and from Studio's
/// store. It runs when the inbox is shown and before a draft is accepted or
/// undone, not only at start: Studio may stay open for weeks.
class ExpireDraftsAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final nowUs = deps.clock().toUtc().microsecondsSinceEpoch;
    final d = state.drafts;
    if (keptDrafts(d.inbox, nowUs).length == d.inbox.length) {
      return null;
    }
    dispatchSync(_Expired(nowUs));
    await dispatchAndWait(KeepDraftsAction(const {}), notify: false);
    return null;
  }
}

class _Expired extends Action {
  _Expired(this.nowUs);

  final int nowUs;

  @override
  AppState? reduce() {
    final d = state.drafts;
    final kept = keptDrafts(d.inbox, nowUs);
    final shown = kept.any((x) => x.id == d.selected);
    return state.copyWith.drafts(
      inbox: kept,
      selected: shown ? d.selected : null,
      base: shown ? d.base : null,
    );
  }
}
