import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/inbox_draft.dart';

part 'drafts_state.freezed.dart';

/// The inbox of what assistants propose (ADR 0058, amendment 2).
@freezed
abstract class DraftsState with _$DraftsState {
  const factory DraftsState({
    /// The drafts kept, the newest first.
    @Default(IListConst([])) IList<InboxDraft> inbox,

    /// The id of the draft on screen.
    String? selected,
  }) = _DraftsState;
}
