import '../../app_state.dart';
import '../../common/action.dart';

/// The popup's ×, Escape or a click beside it: the pipeline popup closes.
class ClosePipelineAction extends Action {
  @override
  AppState? reduce() => flowEditor.pipelineOpen
      ? state.copyWith.flowEditor(pipelineOpen: false, pipelineRow: null)
      : null;
}
