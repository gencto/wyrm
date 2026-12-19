import 'package:models/live_value.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import '../../site/actions/site_answered_action.dart';

/// One batch from `LiveValuesService`: the changed keys only; a null value
/// removes the key. A sample confirms a value the cache held, and its site
/// answers again (docs/design/specs/offline.md §2).
class SetLiveValuesAction extends Action {
  SetLiveValuesAction(this.changed);

  final Map<String, LiveValue?> changed;

  @override
  AppState? reduce() {
    if (changed.isEmpty) {
      return null;
    }
    var values = state.live.values;
    var failed = state.live.failed;
    var restored = state.live.restored;
    for (final MapEntry(:key, :value) in changed.entries) {
      values = value == null ? values.remove(key) : values.add(key, value);
      // A value came: the read works again.
      failed = failed.remove(key);
      restored = restored.remove(key);
    }
    return state.copyWith(
      live: state.live.copyWith(
        values: values,
        failed: failed,
        restored: restored,
      ),
      site: SiteAnsweredAction.answered(
        state.site,
        SiteAnsweredAction.sitesOf(changed.keys),
      ),
    );
  }
}
