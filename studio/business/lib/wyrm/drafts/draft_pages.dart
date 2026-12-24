import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_change.dart';
import 'package:models/inbox_draft.dart';

import '../artifacts/artifact_page.dart';

// The HTML pages of a draft and a person's word for them (ADR 0058,
// amendment 5). The word is given in a dialog of Studio and nowhere else:
// no field of a draft and no tool carries it.

/// The HTML pages [d] adds or changes.
IList<ArtifactDraftChange> pagesOf(InboxDraft d) =>
    d.draft.changes.whereType<ArtifactDraftChange>().toIList();

/// What a person's word for the pages of [d] names: the hash of each text.
/// A word given for other bytes is none.
ISet<String> pageHashesOf(InboxDraft d) =>
    pagesOf(d).map((p) => artifactHash(p.html)).toISet();

/// Whether [trusted] covers every HTML page of [d].
bool pagesTrusted(InboxDraft d, Set<String> trusted) =>
    pageHashesOf(d).every(trusted.contains);
