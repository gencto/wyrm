import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/live_set.dart';
import 'package:models/workspace.dart';

import '../../../wyrm/flow_run.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../live/actions/follow_action.dart';

/// Keeps Flows live while its tab is shown (`flows.follow`): the live list
/// of `dataflows` (`ApplyFlowsListAction`), the `~val` of `dataflows/*`
/// (`ApplyFlowValuesAction`) and the progress of their runs
/// (`dataflows/*/progress/*`, one pattern subscription, ADR 0076). The
/// clock the runs' durations are shown at is read when it starts.
///
/// [show] true starts following, false stops it; null follows again for
/// the site on screen, and does nothing while the tab is hidden.
class FollowFlowsAction extends Action {
  FollowFlowsAction({this.show});

  final bool? show;

  @override
  AppState? reduce() {
    final before = flows.follow;
    final on = show ?? before != null;
    final root = site.root;
    final LiveSet? after;
    if (!on) {
      after = null;
    } else if (root == null || !site.showsWorkspace(Workspace.flows)) {
      // a role that does not reach `dataflows` lists nothing (ADR 0062)
      after = const LiveSet();
    } else {
      final base = '$root/dataflows';
      after = LiveSet(
        // the flows' `~val`, and their runs' progress (ADR 0076)
        values: ['$base/*', progressPattern(base)].lock,
        lists: [base].lock,
      );
    }
    if (after == before) {
      return null;
    }
    dispatchSync(FollowAction(before, after), notify: false);
    final shown = state.copyWith.flows(follow: after);
    // The time the runs' durations are shown at, from now on.
    return before == null ? shown.copyWith.clock(now: deps.clock()) : shown;
  }
}
