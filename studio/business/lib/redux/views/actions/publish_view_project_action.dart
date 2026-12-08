import 'package:async_redux/async_redux.dart';

import '../../../wyrm/views/view_projects.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Publish* (docs/design/specs/views-builder.md): the draft of the
/// project [id] becomes its next version, a copy kept in Studio. Viewers
/// and kiosks show the last version; the draft goes on in the editor.
class PublishViewProjectAction extends Action with NonReentrant {
  PublishViewProjectAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final list = await deps.viewProjects.publish(
      id,
      who: site.userName,
      nowUs: deps.clock().toUtc().microsecondsSinceEpoch,
    );
    return state.copyWith.views(projects: projectEntriesOf(list));
  }
}
