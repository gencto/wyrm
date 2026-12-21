import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:wyrm_core/wyrm_core.dart';

import 'field_hint.dart';

part 'item_spec.freezed.dart';

/// One key of the entries of a list parameter, as the flow catalog
/// describes it (spec 06 0.2.46 `items`, ADR 0077 §5): `conditions`
/// `[{column, op, value}]`, `aggregates`, `mapping`, `rename`.
@freezed
abstract class ItemSpec with _$ItemSpec {
  const factory ItemSpec({
    required String key,
    @Default(TypeCode.string) TypeCode type,
    @Default(false) bool required,
    @Default('') String description,

    /// How the key's value is picked (`editor: column`, `of`).
    FieldHint? hint,
    @Default(IListConst([])) IList<String> choices,

    /// The [choices] that suit a kind of value, by kind (`number`,
    /// `text`, `bool`, `time`, `any`): the operators of a condition.
    @Default(IMapConst({})) IMap<String, IList<String>> groups,

    /// The [choices] that take no value (`is_empty`, `is_true`).
    @Default(ISetConst({})) ISet<String> noValue,
  }) = _ItemSpec;
}
