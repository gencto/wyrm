import '../../app_state.dart';
import '../../common/action.dart';
import '../../login/actions/choose_gateway_action.dart';
import 'pick_found_gateway_action.dart';

/// A found row was tapped (unlock-discover.md §4): its gateway and standby
/// go to the field and the page leaves the list. A gateway whose CA is
/// known is then asked like any other broker; one whose CA waits for the
/// person's check is not reached before the trust (`ConfirmTrustAction`).
/// A row that cannot be used leaves the list as it is.
class ChooseFoundGatewayAction extends Action {
  ChooseFoundGatewayAction(this.found);

  /// The row's site (`discovery.found` key).
  final String found;

  @override
  Future<AppState?> reduce() async {
    final status = await dispatchAndWait(PickFoundGatewayAction(found));
    // The state now, after the pick: a trust may wait.
    if (status.isCompletedOk &&
        discovery.picked == found &&
        discovery.trustPending == null) {
      await dispatchAndWait(ChooseGatewayAction());
    }
    return null;
  }
}
