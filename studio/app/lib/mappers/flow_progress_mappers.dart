import 'package:business/wyrm/flow_run.dart';
import 'package:models/flow_run_state.dart';
import 'package:models/flow_step_state.dart';
import 'package:ui/flows/flow_progress.dart';

/// A step's state as `ui` draws it; null (not known) is
/// [FlowStepStateVm.unknown].
extension FlowStepStateLook on FlowStepState? {
  FlowStepStateVm get vm => switch (this) {
    null => .unknown,
    FlowStepState.pending => .pending,
    FlowStepState.running => .running,
    FlowStepState.done => .done,
    FlowStepState.failed => .failed,
    FlowStepState.cancelled => .cancelled,
  };
}

/// A run's state as `ui` draws it; null (not known) is
/// [FlowRunStateVm.unknown].
extension FlowRunStateLook on FlowRunState? {
  FlowRunStateVm get vm => switch (this) {
    null => .unknown,
    FlowRunState.idle => .idle,
    FlowRunState.running => .running,
    FlowRunState.done => .done,
    FlowRunState.failed => .failed,
  };
}

/// The run of a flow's steps as `ui` draws it (the bar, the pipeline).
extension FlowRunLook on FlowRun {
  FlowRunVm get vm => FlowRunVm(
    pipeline: pipeline,
    number: number,
    state: stale ? .stale : state.vm,
    elapsed: elapsed,
    steps: [for (final s in steps) s.vm],
  );
}

/// One step in its column and lane, as `ui` draws it.
extension StepRunLook on StepRun {
  FlowStepVm get vm => FlowStepVm(
    id: step.name,
    title: step.title,
    state: state.vm,
    stage: step.column,
    lane: step.lane,
    stageName: step.stage,
    duration: duration,
    message: message,
    count: count,
    total: total,
    instances: [
      for (final i in instances)
        FlowStepInstanceVm(
          row: i.row,
          label: i.label,
          state: i.state.vm,
          duration: i.duration,
          message: i.message,
        ),
    ],
  );
}
