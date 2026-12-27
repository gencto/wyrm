import 'package:models/answer_fault.dart';
import 'package:models/login_failure.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/session.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/login_state.dart';

/// Moves the log-in on: the step it is at (0 reaching the gateway, 1 checking
/// the user and the password, 2 reading the role and the sites) and, when it
/// failed, why (docs/design/specs/login.md §5). A new step clears a failure.
class SetLoginProgressAction extends Action {
  SetLoginProgressAction({
    this.step = 0,
    this.failure,
    this.reason,
    this.facts,
    this.found = const {},
  });

  final int step;
  final LoginFailure? failure;

  /// What the gateway or the network said, for the unreachable alert.
  final AnswerFault? reason;

  /// What a typed refusal of ADR 0060 names (the directory's label and
  /// hosts, the IdP's host, the clashing name).
  final RefusalFacts? facts;

  /// What the probes of this log-in found, by origin.
  final Map<String, GatewayProbe> found;

  @override
  AppState reduce() => state.copyWith(
    login: probedLogin(state.login, found).copyWith(
      step: step,
      failure: failure,
      reason: reason,
      refusal: facts,
    ),
  );
}

/// [login] with what the probes [found] by origin: how long each took (-1
/// for no answer), why it did not answer, and whether Cloudflare Access
/// asks for a token in its place. One that answered asks no more.
LoginState probedLogin(LoginState login, Map<String, GatewayProbe> found) =>
    found.entries.fold(login, (l, e) {
      final MapEntry(key: origin, value: p) = e;
      final why = p.why;
      return l.copyWith(
        probes: l.probes.add(origin, p.ms ?? -1),
        faults: why == null
            ? l.faults.remove(origin)
            : l.faults.add(origin, why),
        accessAsks: switch (why) {
          AnswerFaultAccess(:final ask) => l.accessAsks.add(origin, ask),
          _ => l.accessAsks.remove(origin),
        },
      );
    });
