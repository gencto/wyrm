import '../../app_state.dart';
import '../../common/action.dart';

/// The page of a project running in Studio is left: its subscriptions are
/// closed and its values dropped. Nothing happens when the run already
/// ended (*Edit* handed the project to the lab, which owns the bridge
/// now).
class CloseViewRunAction extends Action {
  @override
  AppState? reduce() {
    if (!views.running) {
      return null;
    }
    deps.viewBridge.close();
    return state.copyWith.views(
      running: false,
      open: false,
      readOnly: false,
      data: const .empty(),
      keys: const .empty(),
      children: const .empty(),
    );
  }
}
