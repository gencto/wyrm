import '../../app_state.dart';
import '../../common/action.dart';

/// A part picked on the stage or in *Layers*, by its id; null: none.
class SelectViewPartAction extends Action {
  SelectViewPartAction(this.id);

  final String? id;

  @override
  AppState? reduce() => id == viewEditor.selected
      ? null
      : state.copyWith.viewEditor(selected: id);
}
