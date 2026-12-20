import '../../app_state.dart';
import '../../common/action.dart';

/// The pipeline button pressed (ADR 0076, flow-progress.md §3): the popup
/// opens, every repeated step closed, its durations shown from now.
class OpenPipelineAction extends Action {
  @override
  AppState? reduce() => state.copyWith
      .flowEditor(pipelineOpen: true, pipelineRow: null)
      .copyWith
      .clock(now: deps.clock());
}
