import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

part 'draft_labels.freezed.dart';

/// What a draft may change of a view project beside its texts: its name
/// and labels. Who may open it, whether it may set values and what is
/// published are not among them (ADR 0058, amendment 2).
@freezed
abstract class DraftLabels with _$DraftLabels {
  const factory DraftLabels({
    required String title,
    @Default('') String description,
    @Default(IListConst([])) IList<String> tags,

    /// The style guide's id; null: Studio's.
    String? style,
  }) = _DraftLabels;
}
