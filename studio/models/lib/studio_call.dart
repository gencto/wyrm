import 'package:freezed_annotation/freezed_annotation.dart';

import 'json_value.dart';
import 'studio_call_op.dart';

part 'studio_call.freezed.dart';

/// What the model asks this Studio for while it plans (`studio_calls` of a
/// task's record; ADR 0058, amendment 2).
@freezed
abstract class StudioCall with _$StudioCall {
  const factory StudioCall({
    required int id,

    /// The tool's input; empty for a draft, whose text is asked for.
    required JsonMap args,

    /// Null: this Studio has no such call.
    StudioCallOp? op,

    /// How long the text of a draft is.
    @Default(0) int bytes,

    /// It has its answer, or its time is over.
    @Default(false) bool done,
  }) = _StudioCall;
}
