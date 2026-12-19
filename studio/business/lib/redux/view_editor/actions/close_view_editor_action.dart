import '../../app_state.dart';
import '../../common/action.dart';
import '../models/view_editor_state.dart';

/// The builder is left: its draft is in the store already (every edit
/// saves it), so the state lets it go.
class CloseViewEditorAction extends Action {
  @override
  AppState? reduce() => viewEditor.project == null
      ? null
      : state.copyWith(viewEditor: const ViewEditorState());
}
