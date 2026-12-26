import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/session.dart';
import '../../../wyrm/sign_in.dart';
import '../../../wyrm/sso.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/login_state.dart';

/// Asks each gateway of [text] (a comma list, else the gateway field) whether
/// it is there, and keeps how long it took in `login.probes`: milliseconds,
/// or -1 for no answer within 5 s (docs/design/specs/login.md §6). Runs on
/// open, when a broker is picked and for each broker of the list.
///
/// A probe of the field's gateways also reads `/api/info` of its first gateway that
/// answers: the company sign-in methods and who may use a local account
/// (ADR 0060) go to `session.signInMethods` and `session.localMode`, so the
/// form shows the buttons and the switch of the gateway it names. A gateway
/// that does not answer `/api/info` offers none.
class ProbeGatewayAction extends Action with WaitingAction {
  ProbeGatewayAction([this.text]);

  /// The gateways to probe; null probes the field.
  final String? text;

  @override
  Future<AppState?> reduce() async {
    final gateways = parseGateways(text ?? login.gateway ?? '');
    if (gateways.isEmpty) {
      return null;
    }
    final found = await Future.wait([
      for (final g in gateways) deps.login.probe(g),
    ]);
    final probes = {
      for (final (i, p) in found.indexed) gatewayKey(gateways[i]): p.ms ?? -1,
    };
    final answers = {
      for (final (i, p) in found.indexed) gatewayKey(gateways[i]): p,
    };
    // Read after each wait: another probe may have ended meanwhile, and a
    // field that moved on makes this answer one of another gateway.
    bool ofField() =>
        parseGateways(login.gateway ?? '').firstOrNull == gateways.first;
    LoginState probed() => state.login.copyWith(
      probes: login.probes.addAll(probes.lock),
      accessAsks: accessAsksWith(login.accessAsks, answers),
    );
    if (!ofField()) {
      return state.copyWith(login: probed());
    }
    GatewayInfo? info;
    for (final (i, p) in found.indexed) {
      if (p.answered) {
        info = await deps.login.info(gateways[i]);
        break;
      }
    }
    if (!ofField()) {
      return state.copyWith(login: probed());
    }
    return state.copyWith(
      login: probed().copyWith(
        // why nobody answered; a failed log-in has said its own reason
        reason: login.failure == null && !found.any((p) => p.answered)
            ? found.first.why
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

/// The key of a gateway in `login.probes`: its origin, `scheme://host:port`.
String gatewayKey(GatewayAddress gateway) => gateway.origin;

/// [asks] after the probes [found] by origin: a gateway behind Cloudflare
/// Access asks for its token, one that answered asks no more.
IMap<String, AccessTokenAsk> accessAsksWith(
  IMap<String, AccessTokenAsk> asks,
  Map<String, GatewayProbe> found,
) => found.entries.fold(
  asks,
  (all, e) => switch (e.value.why) {
    AnswerFaultAccess(:final ask) => all.add(e.key, ask),
    _ => all.remove(e.key),
  },
);
