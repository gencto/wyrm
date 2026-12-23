import '../../app_state.dart';
import '../../common/action.dart';
import '../../problems/actions/dismiss_toast_action.dart';
import 'set_studio_setting_action.dart';

/// *Undo* on the notice [id]: the setting a client of Studio's MCP server
/// changed is what it was, and the notice goes.
class UndoStudioSettingAction extends Action {
  UndoStudioSettingAction(this.id);

  final int id;

  @override
  Future<AppState?> reduce() async {
    final change = state.problems.notices
        .where((n) => n.id == id)
        .firstOrNull
        ?.setting;
    if (change == null) {
      return null;
    }
    dispatchSync(DismissToastAction(id));
    await dispatchAndWait(
      SetStudioSettingAction(change.setting, change.before, of: change.of),
    );
    return null;
  }
}
