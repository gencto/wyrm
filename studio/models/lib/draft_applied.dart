import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'draft_labels.dart';

part 'draft_applied.freezed.dart';

/// What an accepted draft did to its project, kept for Undo: what was there
/// before, whole, and what it left, to see that nobody changed it since.
@freezed
abstract class DraftApplied with _$DraftApplied {
  const factory DraftApplied({
    required String project,

    /// The file name of the project's manifest.
    required String manifest,

    /// The SHA-256 of every text it wrote, by file name.
    required IMap<String, String> after,

    /// The labels it left.
    required DraftLabels labels,

    /// The texts of those files before; a file not here was new.
    @Default(IMapConst({})) IMap<String, String> before,

    /// The labels before; null: the project was new.
    DraftLabels? was,
  }) = _DraftApplied;
}
