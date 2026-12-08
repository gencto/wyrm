import 'package:async_redux/async_redux.dart';

import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Save to Studio* in the views lab (docs/studio.md §7.9): keeps the
/// project on screen, its manifest and every document its pages name,
/// among the projects of this computer. A project kept before is replaced
/// and keeps the time it was first kept. Nothing happens when the sample on
/// screen has no project.
class SaveViewProjectAction extends Action with NonReentrant {
  @override
  Future<AppState?> reduce() async {
    final content = projectContentOf(state.views);
    if (content == null) {
      return null;
    }
    final list = await deps.viewProjects.save(
      storedOf(content),
      nowUs: deps.clock().toUtc().microsecondsSinceEpoch,
      who: site.userName,
      pages: pageTitlesOf(content),
    );
    return state.copyWith.views(projects: projectEntriesOf(list));
  }
}
