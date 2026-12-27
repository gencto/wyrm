import '../../../wyrm/broker_addresses.dart';
import '../../../wyrm/gateway_label.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../device/actions/load_device_action.dart';
import '../../discovery/actions/check_typed_gateway_action.dart';
import '../../discovery/actions/close_discovery_action.dart';
import 'probe_gateway_action.dart';
import 'set_gateway_action.dart';

/// The broker is picked (docs/design/specs/login.md §3.1): one of the
/// person's own, the address typed, or the same one once more (*Try
/// again*). Another address of a broker of the list picks that broker. The
/// page leaves the list, the broker is asked afresh — what an earlier probe
/// found is dropped, so the page waits for this answer — and the device
/// unlock of the user is read
/// for it, side by side. One whose certificate is not trusted yet goes to
/// the trust card (`CheckTypedGatewayAction`).
class ChooseGatewayAction extends Action {
  ChooseGatewayAction([this.gateway]);

  /// The field's text of the broker; null keeps what the field holds.
  final String? gateway;

  @override
  Future<AppState?> reduce() async {
    if (discovery.open) {
      dispatchSync(CloseDiscoveryAction(), notify: false);
    }
    dispatchSync(
      _Chosen(
        brokerTextOf(
          gateway ?? login.gateway ?? defaultGateway,
          login.recent,
          login.known,
        ),
      ),
    );
    await Future.wait([
      dispatchAndWait(ProbeGatewayAction()),
      dispatchAndWait(LoadDeviceAction()),
    ]);
    await dispatchAndWait(CheckTypedGatewayAction());
    return null;
  }
}

class _Chosen extends Action {
  _Chosen(this.gateway);

  final String gateway;

  @override
  AppState reduce() {
    final asked = {
      for (final g in brokerAddresses(gateway, login.known)) g.origin,
    };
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
