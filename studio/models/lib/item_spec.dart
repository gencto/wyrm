import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'field_hint.dart';
import 'value_kind.dart';

part 'item_spec.freezed.dart';

/// One key of the entries of a list parameter, as the flow catalog
/// describes it (spec 06 0.2.46 `items`, ADR 0077 §5): `conditions`
/// `[{column, op, value}]`, `aggregates`, `mapping`, `rename`.
@freezed
abstract class ItemSpec with _$ItemSpec {
  const factory ItemSpec({
    required String key,

    /// The entry must have it (`rename`: `from`, `to`).
    @Default(false) bool required,

    /// What the key is, in the catalog's words.
    @Default('') String description,

    /// How the key's value is picked (`editor: column`, `of`).
    FieldHint? hint,
    @Default(IListConst([])) IList<String> choices,

    /// The [choices] that suit a kind of value, by kind: the operators of
    /// a condition. A kind this Studio does not know is left out.
    @Default(IMapConst({})) IMap<ValueKind, IList<String>> groups,

    /// The [choices] that take no value (`is_empty`, `is_true`).
    @Default(ISetConst({})) ISet<String> noValue,
  }) = _ItemSpec;
}
