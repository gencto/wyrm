import '../../../wyrm/device_keys.dart';
import '../../app_state.dart';
import '../../clock/actions/tick_clock_action.dart';
import '../../common/action.dart';
import '../../device/actions/load_device_action.dart';
import 'choose_gateway_action.dart';
import 'probe_gateway_action.dart';
import 'show_gateways_action.dart';

/// The log-in page opens (docs/design/specs/login.md §3): on the list of
/// brokers while none is known, else on the broker used last, which is
/// probed while the device unlock of its user is read, side by side. A page
/// served by its gateway (web) has no list: it asks its own.
class OpenLogInAction extends Action {
  @override
  Future<AppState?> reduce() async {
    // `last today at 08:12`
    dispatchSync(TickClockAction());
    if (onWeb) {
      await dispatchAndWait(ChooseGatewayAction());
      return null;
    }
    if (login.choosing || login.field.main.isEmpty || login.gateway == null) {
      await dispatchAndWait(ShowGatewaysAction());
      return null;
    }
    await Future.wait([
      dispatchAndWait(ProbeGatewayAction()),
      dispatchAndWait(LoadDeviceAction()),
    ]);
    return null;
  }
}
