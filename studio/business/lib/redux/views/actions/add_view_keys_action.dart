import 'package:models/view_key_state.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'sync_view_action.dart';

/// What the broker said about keys the view reads, and the checks run
/// again with it: one state, or none when nothing changed.
class AddViewKeysAction extends Action {
  AddViewKeysAction(this.states);

  final Map<String, ViewKeyState> states;

  @override
  AppState? reduce() {
    if (!views.open) {
      return null;
    }
    final keys = views.keys.addMap(states);
    if (keys == views.keys) {
      return null;
    }
    final next = state.copyWith.views(keys: keys);
    return next.copyWith.views(checks: viewChecksOf(next.views));
  }
}
