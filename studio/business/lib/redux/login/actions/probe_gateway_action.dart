import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/broker_addresses.dart';
import '../../../wyrm/session.dart';
import '../../../wyrm/sign_in.dart';
import '../../../wyrm/sso.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'set_login_progress_action.dart';

/// Asks each address of the broker [text] names (else of the gateway field)
/// whether it is there (`brokerAddresses`), and keeps how long it took in
/// `login.probes`: milliseconds, or -1 for no answer within 5 s
/// (docs/design/specs/login.md §6). Runs on open, when a broker is picked
/// and for each broker of the list. The page goes on with the best address
/// once it is known (`BrokerProbe`); a slower one is added when it answers.
///
/// A probe of the field's broker also reads `/api/info` of that address:
/// the company sign-in methods and who may use a local account (ADR 0060)
/// go to `session.signInMethods` and `session.localMode`, so the form shows
/// the buttons and the switch of the gateway it names. A gateway that does
/// not answer `/api/info` offers none.
class ProbeGatewayAction extends Action with WaitingAction {
  ProbeGatewayAction([this.text]);

  /// The broker to probe, as the field names it; null probes the field.
  final String? text;

  @override
  Future<AppState?> reduce() async {
    final named = text ?? login.gateway ?? '';
    final addresses = brokerAddresses(named, login.known);
    if (addresses.isEmpty) {
      return null;
    }
    final probe = BrokerProbe(deps.login, addresses);
    await probe.first;
    // Read after each wait: another probe may have ended meanwhile, and a
    // field that moved on makes this answer one of another gateway.
    bool ofField() =>
        parseGateways(login.gateway ?? '').firstOrNull == addresses.first;
    final best = probe.best;
    final info = ofField() && best != null ? await deps.login.info(best) : null;
    dispatchSync(
      _Probed({...probe.found}, ofField: ofField(), info: info),
    );
    await probe.all;
    return state.copyWith(login: probedLogin(state.login, probe.found));
  }
}

/// What a probe found so far; [ofField]: of the field's broker, whose gateway
/// says [info] of itself.
class _Probed extends Action {
  _Probed(this.found, {required this.ofField, this.info});

  final Map<String, GatewayProbe> found;
  final bool ofField;
  final GatewayInfo? info;

  @override
  AppState reduce() {
    final probed = probedLogin(state.login, found);
    return !ofField
        ? state.copyWith(login: probed)
        : state.copyWith(
            login: probed.copyWith(
              // why nobody answered; a failed log-in has said its own reason
              reason:
                  login.failure == null && !found.values.any((p) => p.answered)
                  ? found.values.firstOrNull?.why
                  : login.reason,
            ),
            session: state.session.copyWith(
              signInMethods: [
                for (final o in info?.signIn ?? const <SignInOption>[])
                  if (signInMethodOf(o) case final m
                      when ssoComesBack || m.kind != SignInMethodKind.oidc)
                    m,
              ].lock,
              localMode: info?.local ?? LocalAccess.on,
            ),
          );
  }
}
