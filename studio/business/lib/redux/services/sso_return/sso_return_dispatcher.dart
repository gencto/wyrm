import 'package:async_redux/async_redux.dart';

import '../../../wyrm/sso.dart';
import '../../app_state.dart';
import '../../sso_attempt/actions/finish_sso_action.dart';
import 'sso_return.dart';

/// Each return of the browser finishes the sign-in it belongs to.
class SsoReturnDispatcher implements SsoReturnServiceListener {
  SsoReturnDispatcher({required this._store});

  final Store<AppState> _store;

  /// A stream listener does not wait (studio-rules §1): it dispatches and
  /// returns; the action drops a return that is not of the attempt in
  /// flight.
  @override
  void onReturn(SsoReturned returned) =>
      _store.dispatch(FinishSsoAction(returned));
}
