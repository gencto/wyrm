import '../../app_state.dart';
import '../../common/action.dart';

/// The page on the builder's stage, by its id; nothing is picked on it.
class SetViewEditorPageAction extends Action {
  SetViewEditorPageAction(this.page);

  final String page;

  @override
  AppState? reduce() => page == viewEditor.page
      ? null
      : state.copyWith.viewEditor(page: page, selected: null);
}
