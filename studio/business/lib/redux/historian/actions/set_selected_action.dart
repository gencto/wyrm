import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'follow_history_action.dart';

/// Selects the watch group [selected]; another group starts with no point
/// picked.
class SetSelectedAction extends Action {
  SetSelectedAction(this.selected);

  final String? selected;

  /// The group, and while History is shown its subscriptions following
  /// the new group: one state, told when this action ends (studio-rules
  /// §9).
  @override
  AppState? reduce() {
    if (selected != historian.selected) {
      dispatchSync(_Selected(selected), notify: false);
    }
    afterSafely(() => dispatchSync(FollowHistoryAction(), notify: false));
    return null;
  }
}

class _Selected extends Action {
  _Selected(this.selected);

  final String? selected;

  @override
  AppState reduce() => state.copyWith.historian(
    selected: selected,
    points: const IListConst([]),
    series: const IMapConst({}),
  );
}
