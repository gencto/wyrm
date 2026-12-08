import 'package:async_redux/async_redux.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../app_state.dart';
import '../../site/actions/apply_identity_action.dart';
import 'rights.dart';

/// Each document of the `me` stream is one action. A listener does not
/// wait (studio-rules §1): it dispatches and returns.
class RightsDispatcher implements RightsServiceListener {
  RightsDispatcher({required this._store});

  final Store<AppState> _store;

  @override
  void onIdentity(GatewayIdentity me) =>
      _store.dispatch(ApplyIdentityAction(me));
}
