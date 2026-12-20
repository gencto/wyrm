import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'flow_run_state.dart';
import 'repeat_progress.dart';
import 'step_progress.dart';

part 'flow_progress.freezed.dart';

/// The last run of one pipeline of a flow, as the engine publishes it
/// (spec 06 0.2.42, `dataflows/<id>/progress/<pipeline>`): its number
/// (0: never run), state and times, every step by its full name, and the
/// steps of repeated blocks over their instances (0.2.43).
@freezed
abstract class FlowProgress with _$FlowProgress {
  const factory FlowProgress({
    required String pipeline,
    required int run,
    required FlowRunState state,
    DateTime? start,
    DateTime? end,
    @Default(IMapConst({})) IMap<String, StepProgress> steps,
    @Default(IMapConst({})) IMap<String, RepeatProgress> repeated,
  }) = _FlowProgress;
}
