import 'package:models/access_token_ask.dart';

import '../../../wyrm/access_token.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../device/actions/load_device_action.dart';
import 'probe_gateway_action.dart';

/// Keeps the Cloudflare Access service token typed for the field's gateway
/// that asks for one (ADR 0080) and asks the gateway again with it. The
/// token goes to `deps.accessTokens`, never into the state.
class KeepAccessTokenAction extends Action with WaitingAction {
  KeepAccessTokenAction(this.id, this.secret);

  final String id;
  final String secret;

  @override
  Future<AppState?> reduce() async {
    final gateway = login.accessAsked?.origin;
    if (gateway == null) {
      return null;
    }
    final token = AccessToken.of(id, secret);
    if (token == null) {
      return state.copyWith.login(
        accessAsks: login.accessAsks.add(gateway, AccessTokenAsk.invalid),
      );
    }
    deps.accessTokens.write(gateway, token);
    await dispatchAndWait(ProbeGatewayAction());
    if (login.accessAsked == null) {
      // what the gateway says of device keys could not be read before
      await dispatchAndWait(LoadDeviceAction());
    }
    // the alert of the log-in that Access stopped goes with its cause
    return login.accessAsked == null && login.failure == .unreachable
        ? state.copyWith.login(failure: null, reason: null)
        : null;
  }
}
