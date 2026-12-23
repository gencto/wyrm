import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'draft.dart';
import 'draft_fault.dart';
import 'draft_source.dart';
import 'draft_state.dart';

part 'inbox_draft.freezed.dart';

/// A draft in Studio's inbox.
@freezed
abstract class InboxDraft with _$InboxDraft {
  const factory InboxDraft({
    /// Its id on this computer (`d-7`), told to the author.
    required String id,
    required Draft draft,
    required DraftSource source,

    /// When it came, µs since the epoch, UTC.
    required int receivedUs,
    @Default(DraftState.waiting) DraftState state,

    /// What the checks found; none is bad when it came in.
    @Default(IListConst([])) IList<DraftFault> faults,

    /// What the person said when they declined it.
    String? said,
  }) = _InboxDraft;
}
