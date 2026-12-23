import 'package:async_redux/async_redux.dart';
import 'package:models/draft_change.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';

import '../../../wyrm/drafts/apply_draft.dart';
import '../../../wyrm/drafts/draft_base.dart';
import '../../../wyrm/drafts/draft_guard.dart';
import '../../../wyrm/drafts/draft_shown.dart';
import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../flow_editor/actions/open_flow_draft_action.dart';
import '../../view_editor/actions/put_view_texts_action.dart';
import '../../view_editor/actions/save_view_draft_action.dart';
import 'draft_reads.dart';
import 'keep_drafts_action.dart';
import 'put_draft_action.dart';

/// *Accept* of the draft [id], which is on screen (ADR 0058, amendment 2).
/// It does what the screen shows and nothing else: when what is there
/// changed since it was shown, the screen shows that and Accept waits for
/// another press.
///
/// - A view's draft is written to its project: through the builder as one
///   edit when the project is open there, so the next edit keeps it; else
///   into Studio's store. It publishes nothing and gives no permission.
/// - A flow's draft opens in the flow editor as a change nobody deployed;
///   [openedFlow] makes the step there.
///
/// Nothing happens while a [DraftGuard] holds the buttons.
///
/// With [replace] a draft made from an older text is accepted all the same
/// (*Replace anyway*).
class AcceptDraftAction extends Action
    with WaitingAction, NonReentrant, ReadsDraftBase {
  AcceptDraftAction(this.id, {this.replace = false, this.openedFlow});

  final String id;
  final bool replace;

  /// The step to the flow editor of a flow; null for one that is new.
  final NextAction Function(String? flowId)? openedFlow;

  @override
  Future<AppState?> reduce() async {
    final shown = drafts.shown;
    if (shown == null ||
        state.drafts.guard != null ||
        shown.draft.id != id ||
        !(shown.acceptable || replace && shown.replaceable)) {
      return null;
    }
    if (shown.draft.draft.changes.first case final FlowDraftChange c) {
      final open = OpenFlowDraftAction(c, version: shown.flow?.version ?? 0);
      await dispatchAndWait(open);
      if (!open.opened) {
        return null;
      }
      await _settle(shown.draft.copyWith(state: DraftState.accepted));
      if (openedFlow case final then?) {
        await dispatchAndWait(then(open.isNew ? null : c.id)());
      }
      return null;
    }
    // The builder takes it at once, between two of the person's edits.
    final projectId = shown.draft.draft.project;
    if (openProject(projectId) case final open?) {
      await _intoBuilder(shown, open);
      return null;
    }
    final save = _SaveDraft(shown);
    await dispatchAndWait(save, notify: false);
    if (save.opened) {
      // The builder opened it while the store was written and holds the
      // texts from before: it gets them too.
      if (openProject(projectId) case final open?) {
        await _intoBuilder(shown, open);
      }
      return null;
    }
    if (save.accepted case final d?) {
      await dispatchAndWait(KeepDraftsAction({d.id}), notify: false);
    }
    return null;
  }

  Future<void> _intoBuilder(DraftShown shown, DraftProject now) async {
    final fresh = projectShownOf(shown.draft, now, open: true);
    final made = fresh.made;
    if (made == null || !sameOutcome(shown, fresh)) {
      return; // the screen follows the builder: it shows what changed
    }
    dispatchSync(PutViewTextsAction(made.next.docs), notify: false);
    await dispatchAndWait(
      SaveViewDraftAction(labels: made.next.labels),
      notify: false,
    );
    await _settle(
      _accepted(shown.draft, made),
      DraftBaseProject(made.next),
    );
  }

  Future<void> _settle(InboxDraft d, [DraftBase? base]) async {
    dispatchSync(PutDraftAction(d, base: base));
    await dispatchAndWait(KeepDraftsAction({d.id}), notify: false);
  }
}

InboxDraft _accepted(InboxDraft d, DraftMade made) =>
    d.copyWith(state: DraftState.accepted, applied: made.applied);

/// Writes what [shown] makes of its project to Studio's store, in the turn
/// of the builder's saves, so no save of the list crosses another.
class _SaveDraft extends Action with Sequential, ReadsDraftBase {
  _SaveDraft(this.shown);

  final DraftShown shown;

  /// The draft as it stands when it was written; null when it was not.
  InboxDraft? accepted;

  /// The builder holds the project: it takes the draft instead.
  var opened = false;

  @override
  Future<AppState?> reduce() async {
    final id = shown.draft.draft.project ?? '';
    final now = await projectNow(id);
    if (openProject(id) != null) {
      opened = true;
      return null;
    }
    final fresh = projectShownOf(shown.draft, now, open: false);
    final made = fresh.made;
    if (made == null || !sameOutcome(shown, fresh)) {
      return state.drafts.selected == shown.draft.id
          ? state.copyWith.drafts(base: DraftBaseProject(now))
          : null;
    }
    final project = storedDraftOf(made.next);
    final list = await deps.viewProjects.save(
      project,
      nowUs: deps.clock().toUtc().microsecondsSinceEpoch,
      who: site.userName,
      pages: pageTitlesOf(contentOf(project)),
      labels: storedLabelsOf(made.next.labels),
    );
    if (state.viewEditor.project == id && state.viewEditor.docs == now?.docs) {
      opened = true;
      return null;
    }
    final done = accepted = _accepted(shown.draft, made);
    dispatchSync(
      PutDraftAction(
        done,
        base: DraftBaseProject(made.next),
        projects: projectEntriesOf(list),
      ),
    );
    return null;
  }
}
