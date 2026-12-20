import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import '../../live/actions/unwatch_keys_action.dart';
import '../../live/actions/watch_keys_action.dart';

/// The keys Sites shows (`peers.sitesKeys`) are watched, and the ones it
/// watched before are let go, in one state: when Sites comes on screen
/// ([start]) and when another node is picked (an output's upstreams are
/// watched only while it is picked). Nothing while Sites is hidden, or
/// while the keys are the same.
class RewatchSitesAction extends Action {
  RewatchSitesAction({this.start = false});

  /// Sites comes on screen: it watches even when it watched nothing.
  final bool start;

  @override
  AppState? reduce() {
    final before = peers.watching;
    if (before == null && !start) {
      return null;
    }
    final now = peers.sitesKeys;
    if (before != null &&
        now.length == before.length &&
        now.every(before.contains)) {
      return null;
    }
    // Watched before the old ones go, so a key in both stays subscribed.
    dispatchSync(WatchKeysAction(now), notify: false);
    if (before != null) {
      dispatchSync(UnwatchKeysAction(before), notify: false);
    }
    return state.copyWith.peers(watching: now.lock);
  }
}
