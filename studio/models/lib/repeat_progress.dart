import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'flow_step_state.dart';

part 'repeat_progress.freezed.dart';

/// A step of a repeated block over its instances (spec 06 0.2.43: an entry
/// of `repeated`): their aggregate state, how many there are, are done,
/// failed and run, and each instance's step by its row key.
@freezed
abstract class RepeatProgress with _$RepeatProgress {
  const factory RepeatProgress({
    required FlowStepState state,
    @Default(0) int instances,
    @Default(0) int done,
    @Default(0) int failed,
    @Default(0) int running,

    /// The full name of each instance's step (in `steps`), by row key, in
    /// the order the map gives them.
    @Default(IMapConst({})) IMap<String, String> keys,
  }) = _RepeatProgress;
}
