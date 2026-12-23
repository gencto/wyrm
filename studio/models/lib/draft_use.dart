import 'package:freezed_annotation/freezed_annotation.dart';

import 'draft_use_kind.dart';

part 'draft_use.freezed.dart';

/// One thing a project or a flow does with a key, and where: what a person
/// has to see before they accept a draft.
@freezed
abstract class DraftUse with _$DraftUse {
  const factory DraftUse({
    required DraftUseKind kind,

    /// The key or the pattern, or the query as it is declared.
    required String key,

    /// The action, for [DraftUseKind.act].
    String? action,

    /// The page it is on, or the block of the flow; null: the menu.
    String? place,

    /// The HTML file that does it; null: Studio's own parts or a flow.
    String? file,

    /// The flow that does it when it is not the draft's own: one that a
    /// block of the draft's flow places on a site
    /// (`wy/<site>/dataflows/<id>`), and [place] is the placing block, then
    /// the block of that flow.
    String? placed,

    /// An HTML file may do it only after a person allows it (its writes).
    @Default(false) bool off,
  }) = _DraftUse;
}
