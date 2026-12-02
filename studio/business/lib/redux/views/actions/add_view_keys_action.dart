import 'package:models/view_key_state.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'check_view_action.dart';

/// What the broker said about keys the view reads; the checks run again.
class AddViewKeysAction extends Action {
  AddViewKeysAction(this.states);

  final Map<String, ViewKeyState> states;

  @override
  AppState? reduce() {
    if (!views.open) {
      return null;
    }
    return state.copyWith.views(keys: views.keys.addMap(states));
  }

  @override
  void after() {
    super.after();
    dispatchSync(CheckViewAction());
  }
}
