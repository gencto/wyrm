import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/views/actions/edit_view_project_action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/wyrm/views/view_projects.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';

import '../common/preview_windows.dart';
import 'app_router.dart';
import 'go_action.dart';

/// *Edit* of a kept project in Views: its draft becomes what the views lab
/// holds, then the lab opens on it. One intent, one dispatch
/// (studio-rules §9); the lab's own opening tells the screen.
class EditViewAction extends Action {
  EditViewAction(this.id, {this.fromRun = false});

  final String id;

  /// Started from the project's run in Studio: the lab takes that page's
  /// place, so Back returns to Views.
  final bool fromRun;

  @override
  Future<AppState?> reduce() async {
    await dispatchAndWait(EditViewProjectAction(id), notify: false);
    // the route changes, the state does not: nothing to tell
    dispatchSync(
      fromRun
          ? GoAction.replace(const ViewsLabRoute())
          : GoAction.push(const ViewsLabRoute()),
      notify: false,
    );
    return null;
  }
}

/// *Open* of a kept project in Views (board *Open in Studio*): its draft
/// runs inside Studio on live values, under Studio's bar. Nothing happens
/// when the project is not kept.
class RunViewInStudioAction extends Action {
  RunViewInStudioAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final kept = await deps.viewProjects.read(id);
    if (kept == null) {
      return null;
    }
    await dispatchAndWait(
      ShowViewProjectAction(
        contentOf(kept),
        catalog: wyrmCatalogSchemas(),
        writes: views.projects.any((p) => p.id == id && p.writes),
        inStudio: true,
      ),
      notify: false,
    );
    dispatchSync(GoAction.push(const ViewRunRoute()), notify: false);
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

/// What the bar of a project running in Studio starts.
enum ViewBarButton { fullScreen, edit }

/// *Full screen* or *Edit* on the bar of the project running in Studio:
/// its preview window, or the lab on its draft in this page's place. The
/// project is the one on screen when the action runs.
class RunViewBarAction extends Action {
  RunViewBarAction(this.button);

  final ViewBarButton button;

  @override
  Future<AppState?> reduce() async {
    final p = views.keptOnScreen;
    if (p != null) {
      await dispatchAndWait(switch (button) {
        .fullScreen => OpenViewPreviewAction(p.id, p.title),
        .edit => EditViewAction(p.id, fromRun: true),
      }, notify: false);
    }
    return null;
  }
}
