import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'draft_fault.dart';

part 'refused_draft.freezed.dart';

/// A draft of a task of the assistant that did not come into the inbox.
@freezed
abstract class RefusedDraft with _$RefusedDraft {
  const factory RefusedDraft({
    /// Its title; null when the draft did not read.
    String? title,

    /// What was wrong with it; one at least is bad.
    @Default(IListConst([])) IList<DraftFault> faults,
  }) = _RefusedDraft;
}
