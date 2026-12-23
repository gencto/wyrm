import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/draft_side.dart';
import 'package:models/inbox_draft.dart';

import '../../../wyrm/drafts/draft_base.dart';
import '../../../wyrm/drafts/draft_guard.dart';

part 'drafts_state.freezed.dart';

/// The inbox of what assistants propose (ADR 0058, amendment 2).
@freezed
abstract class DraftsState with _$DraftsState {
  const factory DraftsState({
    /// The drafts kept, the newest first.
    @Default(IListConst([])) IList<InboxDraft> inbox,

    /// The id of the draft on screen.
    String? selected,

    /// The number of the next draft (`d-<next>`); never given twice.
    @Default(1) int next,

    /// The change of the draft on screen, from 0, and which text of it.
    @Default(0) int change,
    @Default(DraftSide.proposed) DraftSide side,

    /// What Studio's store or the broker holds of what the draft on screen
    /// changes; null while it is not read. A project open in the builder
    /// is read there.
    DraftBase? base,

    /// Accept waits a moment: no hand of the person made what is on screen.
    DraftGuard? guard,

    /// The parameters of the page on screen: the first child of each
    /// parameter's node.
    @Default(IMapConst({})) IMap<String, String> params,

    /// The values the page on screen reads: path → value.
    @Default(IMapConst({})) IMap<String, Object> data,
  }) = _DraftsState;
}
