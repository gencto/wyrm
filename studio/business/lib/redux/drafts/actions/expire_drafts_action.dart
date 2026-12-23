import '../../../wyrm/drafts/inbox.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'keep_drafts_action.dart';

/// Drops from the state the drafts the inbox keeps no longer (older than
/// [draftKept], or settled ones past [maxSettledDrafts]). It runs when the
/// inbox is shown and before a draft is accepted or undone, not only at
/// start: Studio may stay open for weeks.
///
/// It is one step with no wait, so whoever dispatches it decides on the
/// state as it is when the person pressed. [dropped] says that Studio's
/// store must follow ([ExpiresDrafts.keepExpiry]).
class ExpireDraftsAction extends Action {
  /// Some draft was dropped.
  bool get dropped => _dropped;
  var _dropped = false;

  @override
  AppState? reduce() {
    final d = state.drafts;
    final kept = keptDrafts(
      d.inbox,
      deps.clock().toUtc().microsecondsSinceEpoch,
    );
    if (kept.length == d.inbox.length) {
      return null;
    }
    _dropped = true;
    final shown = kept.any((x) => x.id == d.selected);
    return state.copyWith.drafts(
      inbox: kept,
      selected: shown ? d.selected : null,
      base: shown ? d.base : null,
    );
  }
}

/// An action that acts on the inbox as it is kept now.
mixin ExpiresDrafts on Action {
  /// Drops the drafts kept no longer, at once. True: the store must be
  /// told, with [keepExpiry], once this action has decided what it does.
  bool dropExpired() {
    final expire = ExpireDraftsAction();
    dispatchSync(expire);
    return expire.dropped;
  }

  /// Writes to Studio's store which drafts are left: after [dropExpired]
  /// said true. It is a wait, so what was decided before it is looked at
  /// again after it.
  Future<void> keepExpiry() =>
      dispatchAndWait(KeepDraftsAction(const {}), notify: false);
}
