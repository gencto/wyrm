import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'follow_history_action.dart';

/// Picks the recorded key [key] of the selected group for the trend. A
/// plain pick shows that point alone (a second pick of it clears it);
/// [add] (⌘/Ctrl-click) adds it to the points on the trend, or takes it
/// off when it is there, up to [max] at once (the oldest goes).
class PickPointAction extends Action {
  PickPointAction(this.key, {this.add = false});

  final String key;
  final bool add;

  /// Points on one trend at most.
  static const max = 3;

  /// The points, and while History is shown its subscriptions following
  /// them: one state, told when this action ends (studio-rules §9).
  @override
  AppState? reduce() {
    dispatchSync(_Picked(_picked()), notify: false);
    afterSafely(() => dispatchSync(FollowHistoryAction(), notify: false));
    return null;
  }

  AppState _picked() {
    final now = historian.points;
    final IList<String> next;
    if (!add) {
      next = now.length == 1 && now.first == key
          ? const IListConst([])
          : [key].lock;
    } else if (now.contains(key)) {
      next = now.remove(key);
    } else {
      final grown = now.add(key);
      next = grown.length > max ? grown.removeAt(0) : grown;
    }
    IMap<String, V> keep<V>(IMap<String, V> m) => {
      for (final e in m.entries)
        if (next.contains(e.key)) e.key: e.value,
    }.lock;
    final d = historian.detail;
    return state.copyWith.historian(
      points: next,
      series: keep(historian.series),
      low: keep(historian.low),
      high: keep(historian.high),
      detail: d?.copyWith(
        points: keep(d.points),
        low: keep(d.low),
        high: keep(d.high),
      ),
      hidden: historian.hidden.where(next.contains).toISet(),
      trendGen: historian.trendGen + 1,
    );
  }
}

class _Picked extends Action {
  _Picked(this.next);

  final AppState next;

  @override
  AppState reduce() => next;
}
