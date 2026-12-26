import '../../../wyrm/gateway_label.dart';
import '../../../wyrm/session.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../device/actions/load_device_action.dart';
import '../../discovery/actions/close_discovery_action.dart';
import 'probe_gateway_action.dart';
import 'set_gateway_action.dart';

/// The broker is picked (docs/design/specs/login.md §3.1): one of the
/// person's own, the standby in place of the main, the address typed, or
/// the same one once more (*Try again*). The page leaves the list, the
/// gateway is asked afresh — what an earlier probe found is dropped, so the
/// page waits for this answer — and the device unlock of the user is read
/// for it, side by side.
class ChooseGatewayAction extends Action {
  ChooseGatewayAction([this.gateway]);

  /// The field's text of the broker; null keeps what the field holds.
  final String? gateway;

  @override
  Future<AppState?> reduce() async {
    if (discovery.open) {
      dispatchSync(CloseDiscoveryAction(), notify: false);
    }
    dispatchSync(_Chosen(gateway ?? login.gateway ?? defaultGateway));
    await Future.wait([
      dispatchAndWait(ProbeGatewayAction()),
      dispatchAndWait(LoadDeviceAction()),
    ]);
    return null;
  }
}

class _Chosen extends Action {
  _Chosen(this.gateway);

  final String gateway;

  @override
  AppState reduce() {
    final asked = {for (final g in parseGateways(gateway)) g.origin};
    return state.copyWith(
      login: withGateway(state.login, gateway).copyWith(
        choosing: false,
        failure: null,
        reason: null,
        refusal: null,
        probes: login.probes.removeWhere((o, _) => asked.contains(o)),
      ),
    );
  }
}
