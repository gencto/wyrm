import 'package:models/unlock_stage.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import '../../device/actions/load_keyed_brokers_action.dart';
import '../../discovery/actions/find_gateways_action.dart';
import '../../sso_attempt/actions/cancel_sso_action.dart';
import 'probe_recent_gateways_action.dart';

/// The list of brokers (docs/design/specs/login.md §3.1): the page opens on
/// it while no broker is known, *Change* comes back to it, and so does a
/// certificate that does not match. What belonged to the broker left behind
/// goes: the password, a failure, an unlock form, a waiting trust. The
/// person's own brokers are asked whether they are there, and the network
/// is searched unless a search is still open.
class ShowGatewaysAction extends Action {
  @override
  Future<AppState?> reduce() async {
    dispatchSync(_Choosing());
    await Future.wait([
      dispatchAndWait(CancelSsoAction()),
      dispatchAndWait(ProbeRecentGatewaysAction()),
      dispatchAndWait(LoadKeyedBrokersAction()),
      if (!discovery.open) dispatchAndWait(FindGatewaysAction()),
    ]);
    return null;
  }
}

class _Choosing extends Action {
  @override
  AppState reduce() => state.copyWith(
    login: state.login.copyWith(
      choosing: true,
      // a broker of the list is picked there again; an address typed stays
      // to be mended
      gateway:
          login.recent.contains(login.gateway?.trim()) ||
              discovery.pickedInField != null
          ? ''
          : login.gateway,
      password: null,
      failure: null,
      reason: null,
      refusal: null,
      method: null,
    ),
    device: state.device.copyWith(
      stage: UnlockStage.none,
      refusal: null,
      fallback: null,
    ),
    discovery: state.discovery.copyWith(
      picked: null,
      trustPending: null,
      trustRefused: null,
    ),
  );
}
