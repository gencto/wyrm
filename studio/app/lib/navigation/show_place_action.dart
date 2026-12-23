import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/wyrm/mcp/studio_host.dart';

import 'app_router.dart';
import 'explore_action.dart';
import 'go_action.dart';
import 'view_project_actions.dart';

/// Shows [place] in the main window, over nothing else: a client of
/// Studio's MCP server asked for it, or the person pressed the button the
/// assistant offered.
class ShowPlaceAction extends Action {
  ShowPlaceAction(this.place);

  final StudioPlace place;

  @override
  Future<AppState?> reduce() async {
    dispatchSync(GoAction.popUntilRoot());
    switch (place) {
      case WorkspacePlace(:final workspace):
        dispatchSync(GoAction.workspace(workspace));
      case NodePlace(:final key):
        await dispatchAndWait(ExploreAction(key));
      case ProjectPlace(:final project, :final page):
        dispatchSync(GoAction.workspace(.views));
        await dispatchAndWait(RunViewInStudioAction(project));
        if (page != null) {
          dispatchSync(OpenViewPageAction(page, root: true));
        }
      case FlowPlace(:final id):
        dispatchSync(GoAction.workspace(.flows));
        await dispatchAndWait(GoAction.push(FlowEditorRoute(id: id)));
    }
    return null;
  }
}

/// *Open …* in the conversation of task [id] was pressed: the place the
/// assistant offered as its [index]th.
class ShowOfferedPlaceAction extends Action {
  ShowOfferedPlaceAction(this.id, this.index);

  final String id;
  final int index;

  @override
  Future<AppState?> reduce() async {
    final place = tasks.offers[id]?.elementAtOrNull(index);
    if (place != null) {
      await dispatchAndWait(ShowPlaceAction(place));
    }
    return null;
  }
}
