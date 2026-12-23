import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';
import 'package:storage/storage.dart';

import '../../redux/drafts/models/drafts_state.dart';
import '../decode/kept_draft.dart';

/// The most drafts that wait for the person at a time.
const maxWaitingDrafts = 20;

/// How long a draft is kept, and how many of those already accepted or
/// declined: they are kept for Undo and for their author's question.
const draftKept = Duration(days: 7);
const maxSettledDrafts = 20;

/// The drafts of [inbox] (the newest first) still kept at [nowUs], µs since
/// the epoch.
IList<InboxDraft> keptDrafts(Iterable<InboxDraft> inbox, int nowUs) {
  var settled = 0;
  return [
    for (final d in inbox)
      if (nowUs - d.receivedUs < draftKept.inMicroseconds &&
          (d.state == DraftState.waiting || ++settled <= maxSettledDrafts))
        d,
  ].lock;
}

/// The slice as the store kept it.
DraftsState draftsStateOf(StoredInbox stored, int nowUs) => DraftsState(
  next: stored.next,
  inbox: keptDrafts([
    for (final e in stored.drafts.entries) ?keptDraftOf(e.key, e.value),
  ], nowUs),
);
