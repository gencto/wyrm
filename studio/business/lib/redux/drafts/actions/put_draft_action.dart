import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/view_project_entry.dart';

import '../../../wyrm/drafts/draft_base.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Puts [draft] in the place of the one with its id: it was accepted,
/// declined or undone. [base] is what it changes as it is now, [projects]
/// the list of Studio's projects after it.
class PutDraftAction extends Action {
  PutDraftAction(this.draft, {this.base, this.projects});

  final InboxDraft draft;
  final DraftBase? base;
  final IList<ViewProjectEntry>? projects;

  @override
  AppState? reduce() {
    final d = state.drafts;
    return state.copyWith(
      views: state.views.copyWith(projects: projects ?? views.projects),
      drafts: d.copyWith(
        inbox: d.inbox.map((x) => x.id == draft.id ? draft : x).toIList(),
        base: d.selected == draft.id ? base ?? d.base : d.base,
      ),
    );
  }
}
