import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'flow_step_state.dart';
import 'repeat_row.dart';

part 'repeat_progress.freezed.dart';

/// A step of a repeated block over its instances (spec 06 0.2.43: an entry
/// of `repeated`): their aggregate state, how many there are, are done,
/// failed and run, and each instance by its row number (spec 06 0.2.44).
@freezed
abstract class RepeatProgress with _$RepeatProgress {
  const factory RepeatProgress({
    required FlowStepState state,
    @Default(0) int instances,
    @Default(0) int done,
    @Default(0) int failed,
    @Default(0) int running,

    /// Each instance: its row, its step (in `steps`) and its label, in
    /// row order.
    @Default(IListConst([])) IList<RepeatRow> rows,
  }) = _RepeatProgress;
}
