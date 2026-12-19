import '../../../wyrm/decode/view_draft.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// The width the builder's stage shows (Desktop, Tablet, Phone): a cell's
/// width is set for it.
class SetViewEditorWidthAction extends Action {
  SetViewEditorWidthAction(this.width);

  final ViewCellWidth width;

  @override
  AppState? reduce() => width == viewEditor.width
      ? null
      : state.copyWith.viewEditor(width: width);
}
