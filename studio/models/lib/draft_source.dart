import 'package:freezed_annotation/freezed_annotation.dart';

part 'draft_source.freezed.dart';

/// Who made a draft.
@freezed
sealed class DraftSource with _$DraftSource {
  /// A task of the assistant (`tasks/<id>` of the agent link [link]).
  const factory DraftSource.chat({
    required String link,
    required String task,
  }) = ChatDraftSource;

  /// A client of Studio's MCP server (ADR 0079), by the name the person
  /// gave it. Two clients may have the same one: [id] says which of them it
  /// is; null for a draft kept before there was an id.
  const factory DraftSource.client({required String name, String? id}) =
      ClientDraftSource;
}
