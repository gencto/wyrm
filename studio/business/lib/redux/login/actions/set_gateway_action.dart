import '../../app_state.dart';
import '../../common/action.dart';
import '../models/login_state.dart';

/// The gateway field gets [gateway] whole: a recent chip, the standby
/// swapped in, the default gateway.
class SetGatewayAction extends Action {
  SetGatewayAction(this.gateway);

  final String? gateway;

  @override
  AppState reduce() => state.copyWith(login: withGateway(state.login, gateway));
}

/// The form with [gateway] in its field. A failure is of the gateways it
/// came from: another field lets it go, so a gateway that did not answer
/// does not keep the next one "down" and its device unlock off (owner
/// report 2026-12-10). The same text keeps it.
LoginState withGateway(LoginState login, String? gateway) =>
    gateway == login.gateway
    ? login
    : login.copyWith(
        gateway: gateway,
        failure: null,
        reason: null,
        refusal: null,
      );
