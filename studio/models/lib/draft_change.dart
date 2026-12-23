import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import 'json_value.dart';

part 'draft_change.freezed.dart';

/// One change of a draft. `base` is what the author read before they
/// changed it (the hash of the text, a flow's version); null: it is new.
@freezed
sealed class DraftChange with _$DraftChange {
  /// The project's own settings; what is null stays as it is.
  const factory DraftChange.project({
    /// The hash of the manifest.
    String? base,
    String? title,
    String? description,
    IList<String>? tags,

    /// The style guide's id; empty: none.
    String? style,

    /// The page shown first.
    String? home,

    /// The menu, as the manifest writes it.
    JsonList? nav,
  }) = ProjectDraftChange;

  /// A page, whole.
  const factory DraftChange.page({
    required String page,
    required String title,

    /// Its A2UI messages, one line each, as a project keeps them.
    required String doc,
    String? base,
  }) = PageDraftChange;

  /// An HTML page (ADR 0058), whole.
  const factory DraftChange.artifact({
    required String file,
    required String title,
    required String html,

    /// The keys it reads, those it would write, and the DQL queries it asks.
    required IList<String> reads,
    @Default(IListConst([])) IList<String> writes,
    @Default(IListConst([])) IList<String> queries,
    String? base,
  }) = ArtifactDraftChange;

  /// A dataflow, whole (spec 06).
  const factory DraftChange.flow({
    required String id,
    required JsonMap def,

    /// The version it was made from.
    int? base,
  }) = FlowDraftChange;
}
