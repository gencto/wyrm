import 'package:async_redux/async_redux.dart';
import 'package:models/draft_labels.dart';
import 'package:storage/storage.dart';

import '../../../wyrm/drafts/draft_base.dart';
import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Keeps the builder's draft among Studio's projects. Every edit runs it;
/// the saves run one at a time, in the order of the edits, and each writes
/// the draft as it is when its turn comes.
class SaveViewDraftAction extends Action with Sequential {
  /// With [labels] the project's name and labels are kept too, in the same
  /// write (an accepted draft of the inbox, or its Undo).
  SaveViewDraftAction({this.labels});

  final DraftLabels? labels;

  @override
  Future<AppState?> reduce() async {
    final e = state.viewEditor;
    final (id, manifest) = (e.project, e.manifest);
    final entry = views.projects.where((p) => p.id == id).firstOrNull;
    if (id == null || manifest == null || entry == null) {
      return null;
    }
    final project = StoredProject(
      id: id,
      title: labels?.title ?? entry.title,
      manifest: manifest,
      docs: e.docs.unlock,
    );
    final list = await deps.viewProjects.save(
      project,
      nowUs: deps.clock().toUtc().microsecondsSinceEpoch,
      who: site.userName,
      pages: pageTitlesOf(contentOf(project)),
      labels: storedLabelsOf(labels),
    );
    return state.copyWith.views(projects: projectEntriesOf(list));
  }
}
