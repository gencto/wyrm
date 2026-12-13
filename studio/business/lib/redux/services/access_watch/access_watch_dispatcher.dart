import 'package:async_redux/async_redux.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../app_state.dart';
import '../../session/actions/follow_access_action.dart';
import 'access_watch.dart';

/// Each answer about the access request moves the no-role screen on.
class AccessWatchDispatcher implements AccessWatchServiceListener {
  AccessWatchDispatcher({required this._store});

  final Store<AppState> _store;

  /// A listener does not wait (studio-rules §1): it dispatches and
  /// returns.
  @override
  void onAccess(AccessAsk ask) => _store.dispatch(FollowAccessAction(ask));

  @override
  void onLost() => _store.dispatch(FollowAccessAction.lost());
}
