import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../../wyrm/flow_view/flow_view.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'leave_block_action.dart';

/// A pill of the pipeline popup picked, by its step's [name] (ADR 0076,
/// flow-progress.md §3): a repeated step opens in place to its instances,
/// or closes; any other step closes the popup and selects the block of the
/// flow that holds it, back on the flow's own level first, so it can be
/// seen. One state for all of it.
class PickStepAction extends Action {
  PickStepAction(this.name);

  final String name;

  @override
  AppState? reduce() {
    final step = editorStepsOf(
      state,
    ).steps.where((s) => s.name == name).firstOrNull;
    if (step == null) {
      return null;
    }
    if (step.repeated || step.copies.isNotEmpty) {
      return state.copyWith.flowEditor(
        pipelineRow: flowEditor.pipelineRow == name ? null : name,
      );
    }
    if (flowEditor.frames.isNotEmpty) {
      dispatchSync(
        LeaveBlockAction(levels: flowEditor.frames.length),
        notify: false,
      );
    }
    final there = flowEditor.draft?.blocks.containsKey(step.block) ?? false;
    return state.copyWith.flowEditor(
      pipelineOpen: false,
      pipelineRow: null,
      selectedBlock: there ? step.block : flowEditor.selectedBlock,
      selection: there ? {step.block}.lock : flowEditor.selection,
    );
  }
}
