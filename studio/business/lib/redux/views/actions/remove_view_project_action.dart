import 'package:async_redux/async_redux.dart';

import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Remove…* of a project (docs/design/specs/views-builder.md): its draft
/// and every version leave this computer.
class RemoveViewProjectAction extends Action with NonReentrant {
  RemoveViewProjectAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final list = await deps.viewProjects.remove(id);
    return state.copyWith.views(projects: projectEntriesOf(list));
  }
}
