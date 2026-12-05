import '../../app_state.dart';
import '../../common/action.dart';

/// A project picked in the Views workspace, by its id; the same one again
/// lets it go.
class SetSelectedViewProjectAction extends Action {
  SetSelectedViewProjectAction(this.id);

  final String? id;

  @override
  AppState? reduce() => state.copyWith.views(
    selectedProject: id == views.selectedProject ? null : id,
  );
}
