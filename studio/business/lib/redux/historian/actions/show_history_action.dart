import '../../app_state.dart';
import '../../common/action.dart';
import 'find_readable_points_action.dart';
import 'follow_history_action.dart';
import 'read_trend_series_action.dart';
import 'read_trend_window_action.dart';

/// History comes on screen (its workspace tab is the active one): it
/// follows `sys/history` and the picked points, and the picked points'
/// series are read again, with the window when one is open.
///
/// Rebuilds, decided: following changes nothing History draws before the
/// values come (`notify: false`); each read notifies for what it changes.
/// This action changes no state itself (`null`).
///
/// A session that does not manage the watch groups sees the points it may
/// read that are recorded (ADR 0062): they are searched for once, when
/// none were found yet.
class ShowHistoryAction extends Action {
  @override
  Future<AppState?> reduce() async {
    if (!site.isAdmin) {
      if (historian.readable.isEmpty && !waiting.findReadablePoints) {
        await dispatchAndWait(FindReadablePointsAction());
      }
      return null;
    }
    dispatchSync(FollowHistoryAction(show: true), notify: false);
    if (historian.points.isNotEmpty) {
      await dispatchAndWaitAll([
        ReadTrendSeriesAction(),
        if (historian.window != null) ReadTrendWindowAction(),
      ]);
    }
    return null;
  }
}
