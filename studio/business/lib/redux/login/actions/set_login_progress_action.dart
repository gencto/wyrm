import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/login_failure.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Moves the log-in on: the step it is at (0 reaching the gateway, 1 checking
/// the user and the password, 2 reading the role and the sites) and, when it
/// failed, why (docs/design/specs/login.md §5). A new step clears a failure.
class SetLoginProgressAction extends Action {
  SetLoginProgressAction({
    this.step = 0,
    this.failure,
    this.reason,
    this.facts,
    this.probes = const {},
    this.accessAsks,
  });

  final int step;
  final LoginFailure? failure;

  /// What the gateway or the network said, for the unreachable alert.
  final AnswerFault? reason;

  /// What a typed refusal of ADR 0060 names (the directory's label and
  /// hosts, the IdP's host, the clashing name).
  final RefusalFacts? facts;

  /// Probe results to add to `login.probes` (milliseconds, -1 no answer).
  final Map<String, int> probes;

  /// The gateways that Cloudflare Access hides, when the probes said.
  final IMap<String, AccessTokenAsk>? accessAsks;

  @override
  AppState reduce() => state.copyWith.login(
    step: step,
    failure: failure,
    reason: reason,
    refusal: facts,
    probes: state.login.probes.addAll(probes.lock),
    accessAsks: accessAsks ?? state.login.accessAsks,
  );
}
