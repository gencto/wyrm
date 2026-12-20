import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/clock/actions/tick_clock_action.dart';
import 'package:business/redux/flow_editor/actions/close_pipeline_action.dart';
import 'package:business/redux/flow_editor/actions/open_pipeline_action.dart';
import 'package:business/redux/flow_editor/actions/open_repeat_row_action.dart';
import 'package:business/redux/flow_editor/actions/pick_step_action.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/flows/flow_pipeline_view.dart';
import 'package:ui/flows/flow_progress.dart';

import '../common/every.dart';
import '../mappers/flow_progress_mappers.dart';

/// The pipeline of the flow editor (ADR 0076, flow-progress.md §3): the
/// deployed flow's last run as the popup draws it, whether the popup
/// shows, and what its button, its close, its pills and their rows do.
/// [builder] builds the editor page with it. While the popup shows a step
/// that runs, its durations move on every second (`clock.now`).
class FlowPipelineConnector extends StatelessWidget {
  const FlowPipelineConnector({required this.builder, super.key});

  final ValueWidgetBuilder<FlowPipelineHostVm> builder;

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => Every(
      period: const Duration(seconds: 1),
      enabled: vm.ticking,
      onTick: vm.onTick,
      child: builder(context, vm.host, null),
    ),
  );
}

/// Factory that creates a view-model for the StoreConnector.
class _Factory extends VmFactory<AppState, FlowPipelineConnector, _Vm>
    with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(
    host: FlowPipelineHostVm(
      pipeline: FlowPipelineVm(
        run: flowEditor.run?.vm ?? const FlowRunVm(steps: []),
        selected: flowEditor.pipelineSelected,
        open: flowEditor.pipelineRow,
      ),
      open: flowEditor.pipelineOpen,
      onOpen: () => dispatchSync(OpenPipelineAction()),
      onClose: () => dispatchSync(ClosePipelineAction()),
      onStep: (name) => dispatchSync(PickStepAction(name)),
      onRow: (r) => dispatchSync(OpenRepeatRowAction.ofStep(r.step, r.row)),
    ),
    ticking: flowEditor.pipelineOpen && (flowEditor.run?.ticking ?? false),
    onTick: () => dispatchSync(TickClockAction()),
  );
}

/// What the pipeline draws ([host], [ticking]: compared) and the tick.
class _Vm extends Vm {
  _Vm({required this.host, required this.ticking, required this.onTick})
    : super(equals: [host, ticking]);

  final FlowPipelineHostVm host;
  final bool ticking;
  final VoidCallback onTick;
}
