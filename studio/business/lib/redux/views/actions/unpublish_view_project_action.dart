import 'package:async_redux/async_redux.dart';

import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Unpublish* (docs/design/specs/views-builder.md): the publication of
/// the project [id] is taken back. Its versions stay in Studio; no viewer
/// opens them until it is published again.
class UnpublishViewProjectAction extends Action with NonReentrant {
  UnpublishViewProjectAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final list = await deps.viewProjects.unpublish(id);
    return state.copyWith.views(projects: projectEntriesOf(list));
  }
}
