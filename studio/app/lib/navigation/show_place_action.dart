import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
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
  ShowPlaceAction(this.place, {this.still = _always});

  final StudioPlace place;

  /// Whoever asked still waits: past that, the steps not yet made are left.
  final StillWanted still;

  static bool _always() => true;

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
        await dispatchAndWait(RunViewInStudioAction(project, still: still));
        if (page != null && still()) {
          dispatchSync(OpenViewPageAction(page, root: true));
        }
      case FlowPlace(:final id):
        dispatchSync(GoAction.workspace(.flows));
        await dispatchAndWait(GoAction.push(FlowEditorRoute(id: id)));
      case InboxPlace(:final id):
        await dispatchAndWait(SelectDraftAction.shown(id));
        if (!still() || appRouter.current.name == DraftsRoute.name) {
          return null; // too late, or the person opened it meanwhile
        }
        await dispatchAndWait(GoAction.push(const DraftsRoute()));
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
