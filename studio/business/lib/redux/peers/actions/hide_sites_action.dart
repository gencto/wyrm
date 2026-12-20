import '../../app_state.dart';
import '../../common/action.dart';
import '../../live/actions/unwatch_keys_action.dart';

/// Sites leaves the screen: the keys it watched (`peers.watching`, the
/// very ones, whatever is picked now) are watched no longer.
class HideSitesAction extends Action {
  @override
  AppState? reduce() {
    final watched = peers.watching;
    if (watched == null) {
      return null;
    }
    dispatchSync(UnwatchKeysAction(watched), notify: false);
    return state.copyWith.peers(watching: null);
  }
}
