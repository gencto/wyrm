import 'package:async_redux/async_redux.dart';
import 'package:models/draft_applied.dart';
import 'package:models/draft_state.dart';
import 'package:models/draft_undo.dart';
import 'package:models/inbox_draft.dart';

import '../../../wyrm/drafts/apply_draft.dart';
import '../../../wyrm/drafts/draft_base.dart';
import '../../../wyrm/drafts/draft_shown.dart';
import '../../../wyrm/drafts/inbox.dart';
import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../view_editor/actions/open_view_editor_action.dart';
import '../../view_editor/actions/put_view_texts_action.dart';
import '../../view_editor/actions/save_view_draft_action.dart';
import 'draft_reads.dart';
import 'expire_drafts_action.dart';
import 'keep_drafts_action.dart';
import 'put_draft_action.dart';

/// *Undo* of the accepted draft [id]: the project gets back its texts, its
/// name and its labels, and the draft waits again (while fewer than
/// `maxWaitingDrafts` wait; else it is declined). A project the draft made
/// is removed. Nothing happens when somebody changed since what the draft
/// had changed ([DraftUndo]).
class UndoDraftAction extends Action
    with WaitingAction, NonReentrant, ReadsDraftBase, ExpiresDrafts {
  UndoDraftAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final dropped = dropExpired();
    if (dropped) {
      await dispatchAndWait(KeepDraftsAction(const {}), notify: false);
    }
    final d = drafts.byId(id, DraftState.accepted);
    final applied = d?.applied;
    if (d == null || applied == null) {
      return null;
    }
    final open = openProject(applied.project);
    if (open == null) {
      final undo = _UndoStored(d, applied);
      await dispatchAndWait(undo, notify: false);
      // The builder opened it while the store was written: it holds the
      // draft's texts, and its next edit would bring them back.
      final late = openProject(applied.project);
      final was = late == null ? null : undoDraft(applied, late);
      if (undo.done && was != null && was.docs != late?.docs) {
        dispatchSync(PutViewTextsAction(was.docs), notify: false);
        await dispatchAndWait(
          SaveViewDraftAction(labels: was.labels),
          notify: false,
        );
      }
      if (undo.done) {
        await dispatchAndWait(KeepDraftsAction({id}), notify: false);
      }
      return null;
    }
    final was = undoDraft(applied, open);
    if (was == null) {
      return null;
    }
    dispatchSync(PutViewTextsAction(was.docs), notify: false);
    await dispatchAndWait(
      SaveViewDraftAction(labels: was.labels),
      notify: false,
    );
    dispatchSync(
      PutDraftAction(_undone(d, drafts.waiting), base: DraftBaseProject(was)),
    );
    await dispatchAndWait(KeepDraftsAction({id}), notify: false);
    return null;
  }
}

/// [d] after its Undo: it waits again while the inbox has room for it
/// ([waiting] drafts wait now). With [maxWaitingDrafts] waiting it is
/// declined instead: the person took it back, and no author gets a place
/// in the inbox beyond the bound.
InboxDraft _undone(InboxDraft d, int waiting) => d.copyWith(
  state: waiting < maxWaitingDrafts ? DraftState.waiting : DraftState.declined,
  applied: null,
);

/// The Undo in Studio's store, in the turn of the builder's saves.
class _UndoStored extends Action with Sequential, ReadsDraftBase {
  _UndoStored(this.draft, this.applied);

  final InboxDraft draft;
  final DraftApplied applied;
  var done = false;

  @override
  Future<AppState?> reduce() async {
    final id = applied.project;
    final now = await projectNow(id);
    final shown = projectShownOf(
      draft,
      now,
      open: openProject(id) != null,
      entry: views.projects.where((p) => p.id == id).firstOrNull,
    );
    final was = shown.now;
    if (shown.undo != DraftUndo.possible || openProject(id) != null) {
      return state.drafts.selected == draft.id
          ? state.copyWith.drafts(base: DraftBaseProject(now))
          : null;
    }
    final project = was == null ? null : storedDraftOf(was);
    final list = project == null
        ? await deps.viewProjects.remove(id)
        : await deps.viewProjects.save(
            project,
            nowUs: deps.clock().toUtc().microsecondsSinceEpoch,
            who: site.userName,
            pages: pageTitlesOf(contentOf(project)),
            labels: storedLabelsOf(was!.labels),
          );
    done = true;
    // a builder that was opening meanwhile read the draft's texts
    await waitAllActionTypes([OpenViewEditorAction]);
    dispatchSync(
      PutDraftAction(
        _undone(draft, drafts.waiting),
        base: DraftBaseProject(was),
        projects: projectEntriesOf(list),
      ),
    );
    return null;
  }
}
