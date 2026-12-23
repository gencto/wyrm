import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_source.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/mcp_refusal.dart';

import 'studio_tool.dart';

/// The drafts a client may ask about: those it proposed itself. A name is
/// not enough, for two clients can have the same one.
extension OwnDrafts on ToolCall {
  /// Who the drafts of this client are from.
  DraftSource get asSource =>
      DraftSource.client(name: client.name, id: client.id);

  /// Its drafts that are still kept, the newest first.
  IList<InboxDraft> get ownDrafts => drafts.inbox.where(_own).toIList();

  /// Its draft [id]. One of somebody else is refused as one that is not
  /// there.
  InboxDraft ownDraft(String id) =>
      ownDrafts.where((d) => d.id == id).firstOrNull ??
      (throw const ToolRefused(
        McpRefusal.notFound,
        'This client has no such draft, or it is no longer kept.',
      ));

  bool _own(InboxDraft d) => switch (d.source) {
    ClientDraftSource(:final id) => id == client.id,
    ChatDraftSource() => false,
  };
}
