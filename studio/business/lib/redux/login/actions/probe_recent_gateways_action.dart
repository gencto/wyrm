import '../../app_state.dart';
import '../../common/action.dart';
import 'probe_gateway_action.dart';

/// Asks each of the person's own brokers whether it is there, side by side,
/// so the list says it of all of them and not only of the last one used.
class ProbeRecentGatewaysAction extends Action {
  @override
  Future<AppState?> reduce() async {
    await Future.wait([
      for (final gateway in login.recent)
        dispatchAndWait(ProbeGatewayAction(gateway)),
    ]);
    return null;
  }
}
