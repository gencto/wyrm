import '../../app_state.dart';
import '../../common/action.dart';
import 'probe_gateway_action.dart';

/// Forgets the Cloudflare Access service token of the field's gateway that
/// refused it (ADR 0080) and asks the gateway again without one.
class ForgetAccessTokenAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final gateway = login.accessAsked?.origin;
    if (gateway == null) {
      return null;
    }
    deps.accessTokens.delete(gateway);
    await dispatchAndWait(ProbeGatewayAction());
    return null;
  }
}
