import 'package:freezed_annotation/freezed_annotation.dart';

import 'flow_step_state.dart';

part 'step_progress.freezed.dart';

/// One step in the last run of a pipeline (spec 06 0.2.42: an entry of
/// `steps` in `dataflows/<id>/progress/<pipeline>`).
@freezed
abstract class StepProgress with _$StepProgress {
  const factory StepProgress({
    required FlowStepState state,

    /// The words of its last report (at most 256 characters).
    String? message,

    /// When it started running and when it ended.
    DateTime? start,
    DateTime? end,

    /// A step with `total`: the `done` events counted, and the total.
    int? count,
    int? total,
  }) = _StepProgress;
}
