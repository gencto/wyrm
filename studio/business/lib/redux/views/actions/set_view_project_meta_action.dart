import 'package:async_redux/async_redux.dart';
import 'package:models/view_project_meta.dart';

import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Changes what names and labels the project [id]: its name, tags,
/// description, style guide and who may open it. Its documents stay.
class SetViewProjectMetaAction extends Action with NonReentrant {
  SetViewProjectMetaAction(this.id, this.meta);

  final String id;
  final ViewProjectMeta meta;

  @override
  Future<AppState?> reduce() async {
    final list = await deps.viewProjects.setMeta(id, storedMetaOf(meta));
    return state.copyWith.views(projects: projectEntriesOf(list));
  }
}
