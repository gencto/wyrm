import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/views/actions/edit_view_project_action.dart';

import '../common/preview_windows.dart';
import 'app_router.dart';
import 'go_action.dart';

/// *Edit* of a kept project in Views: its draft becomes what the views lab
/// holds, then the lab opens on it. One intent, one dispatch
/// (studio-rules §9); the lab's own opening tells the screen.
class EditViewAction extends Action {
  EditViewAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    await dispatchAndWait(EditViewProjectAction(id), notify: false);
    // the route changes, the state does not: nothing to tell
    dispatchSync(GoAction.push(const ViewsLabRoute()), notify: false);
    return null;
  }
}

/// *Open* of a kept project: its preview window (docs/studio.md §7.9), the
/// one open already or a new one. Nothing happens where Studio has no
/// preview windows (the web, a test).
class OpenViewPreviewAction extends Action {
  OpenViewPreviewAction(this.id, this.title);

  final String id;
  final String title;

  @override
  Future<AppState?> reduce() async {
    await PreviewWindows.running?.open(id, title);
    return null;
  }
}
