import '../../app_state.dart';
import '../../common/action.dart';

/// An entry picked in the builder's *Menu*, by its path (`2`, `2/0`); the
/// same one again lets it go.
class SelectViewMenuItemAction extends Action {
  SelectViewMenuItemAction(this.path);

  final String path;

  @override
  AppState? reduce() => state.copyWith.viewEditor(
    menuPicked: path == state.viewEditor.menuPicked ? null : path,
  );
}
