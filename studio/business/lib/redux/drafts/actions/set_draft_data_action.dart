import '../../app_state.dart';
import '../../common/action.dart';

/// One batch of values the page of the draft on screen reads: path → value.
/// A null value removes the path and everything below it.
class SetDraftDataAction extends Action {
  SetDraftDataAction(this.changed);

  final Map<String, Object?> changed;

  @override
  AppState? reduce() {
    if (state.drafts.selected == null) {
      return null;
    }
    var data = state.drafts.data;
    for (final MapEntry(key: path, :value) in changed.entries) {
      if (value != null) {
        data = data.add(path, value);
      } else {
        final below = '$path/';
        data = data.removeWhere((k, _) => k == path || k.startsWith(below));
      }
    }
    return data == state.drafts.data ? null : state.copyWith.drafts(data: data);
  }
}
