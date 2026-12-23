import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'draft_change.dart';

part 'draft.freezed.dart';

/// What an assistant proposes (ADR 0058, amendment 2): changes of one view
/// project, or one flow, taken or left as a whole. It changes nothing by
/// itself: a person accepts it in Studio.
@freezed
abstract class Draft with _$Draft {
  const factory Draft({
    /// A few words, as on a card.
    required String title,

    /// The changes, in the author's order.
    required IList<DraftChange> changes,

    /// Why, in a sentence.
    String? why,

    /// The project the changes are of; null when the draft is a flow.
    String? project,
  }) = _Draft;
}
