import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft.dart';
import 'package:models/draft_fault.dart';
import 'package:models/draft_place.dart';
import 'package:models/draft_source.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/view_check_level.dart';
import 'package:storage/storage.dart';

import '../../../wyrm/drafts/draft_answer.dart';
import '../../../wyrm/drafts/inbox.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'checks_draft.dart';
import 'draft_reads.dart';
import 'guards_drafts.dart';
import 'keep_drafts_action.dart';

/// Takes the draft [text] (JSON of `contracts/studio/draft.schema.json`)
/// into the inbox: the one way in, for the chat and for Studio's MCP server
/// (ADR 0058, amendment 2). [source] says who proposed it: the caller knows
/// it, the text never says it.
///
/// It is read and checked first; then it waits for the person and changes
/// nothing. [answer] is for the author, once the dispatch ended:
///
///     final take = TakeDraftAction(text, source: source);
///     await store.dispatchAndWait(take);
///     switch (take.answer) { … }
///
/// A draft that is refused is an answer, not a failure: nothing opens on the
/// person's screen.
class TakeDraftAction extends Action with ReadsDraftBase, ChecksDraft {
  TakeDraftAction(this.text, {required this.source, this.still})
    : super(quiet: true);

  final String text;
  final DraftSource source;

  /// Whether the author may still propose, asked once the check is done and
  /// right before the draft goes in; null: it may.
  final bool Function()? still;

  /// Whether the draft waits, and all that was found in it.
  DraftAnswer get answer => _answer;
  DraftAnswer _answer = _refused('Studio could not check the draft now.');

  @override
  Future<AppState?> reduce() async {
    if (drafts.waiting >= maxWaitingDrafts) {
      _answer = _full;
      return null;
    }
    final checked = await check(text);
    final draft = checked.good;
    if (draft == null) {
      _answer = DraftRefused(checked.faults);
      return null;
    }
    if (!(still?.call() ?? true)) {
      _answer = _refused('Studio takes no draft from this author any more.');
      return null;
    }
    final put = _PutTaken(draft, source, checked.faults, checked.place);
    dispatchSync(put);
    final id = put.id;
    if (id == null) {
      _answer = _full;
      return null;
    }
    await dispatchAndWait(KeepDraftsAction({id}), notify: false);
    _answer = DraftTaken(id, checked.faults);
    return null;
  }
}

/// The last step, all at once: many drafts may be checked at a time, and
/// none takes the number or the place of another. It never takes the place
/// of the draft on screen; its row may move that one's buttons, so they
/// wait a moment.
class _PutTaken extends Action with GuardsDrafts {
  _PutTaken(this.draft, this.source, this.faults, this.place);

  final Draft draft;
  final DraftSource source;
  final IList<DraftFault> faults;
  final DraftPlace? place;

  /// The id it was given; null when the inbox is full.
  String? id;

  @override
  AppState? reduce() {
    final nowUs = deps.clock().toUtc().microsecondsSinceEpoch;
    final kept = keptDrafts(state.drafts.inbox, nowUs);
    final waiting = kept.where((d) => d.state == DraftState.waiting);
    if (waiting.length >= maxWaitingDrafts) {
      return null;
    }
    final given = id = Drafts.idOf(state.drafts.next);
    return state.copyWith.drafts(
      next: state.drafts.next + 1,
      guard: state.drafts.selected == null ? null : guard(),
      inbox: kept.insert(
        0,
        InboxDraft(
          id: given,
          draft: draft,
          source: source,
          receivedUs: nowUs,
          faults: faults,
          place: place,
        ),
      ),
    );
  }
}

final DraftRefused _full = _refused(
  'The inbox is full: $maxWaitingDrafts drafts wait for the person.',
);

DraftRefused _refused(String text) => DraftRefused(
  [DraftFault(level: ViewCheckLevel.bad, text: text)].lock,
);
