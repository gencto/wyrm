import 'package:freezed_annotation/freezed_annotation.dart';

import 'hint_editor.dart';

part 'field_hint.freezed.dart';

/// What the flow catalog says of how a value is picked (spec 06 0.2.46,
/// ADR 0077 §5): `editor` with `of` (the input port whose table gives the
/// columns; for a table editor the parameter that names its variable) or
/// `of_type` (the block type a `node_ref` names).
@freezed
abstract class FieldHint with _$FieldHint {
  const factory FieldHint({
    required HintEditor editor,

    /// The input port (or the `node_ref` parameter) whose table gives the
    /// columns.
    String? of,

    /// The type of the blocks a [HintEditor.nodeRef] may name.
    String? ofType,
  }) = _FieldHint;
}
