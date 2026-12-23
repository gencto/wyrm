import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/wyrm/mcp/studio_host.dart' show StillWanted;
import 'package:business/wyrm/views/view_projects.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';

import '../common/preview_windows.dart';
import 'app_router.dart';
import 'go_action.dart';

/// *Edit* of a kept project: the builder opens on its draft
/// (docs/design/specs/views-builder.md, phase 5). [fromRun]: started from
/// the project's run in Studio, whose page the builder takes the place of,
/// so Back returns to Views.
class EditViewAction extends Action {
  EditViewAction(this.id, {this.fromRun = false});

  final String id;
  final bool fromRun;

  @override
  AppState? reduce() {
    // the route changes, the state does not: nothing to tell
    dispatchSync(
      fromRun
          ? GoAction.replace(ViewEditorRoute(id: id))
          : GoAction.push(ViewEditorRoute(id: id)),
      notify: false,
    );
    return null;
  }
}

/// *Open* of a kept project in Views (board *Open in Studio*): its draft
/// runs inside Studio on live values, under Studio's bar. Nothing happens
/// when the project is not kept.
class RunViewInStudioAction extends Action {
  RunViewInStudioAction(this.id, {this.still});

  final String id;

  /// Whether it is still wanted, asked after each wait; null: it is.
  final StillWanted? still;

  bool get _wanted => still?.call() ?? true;

  @override
  Future<AppState?> reduce() async {
    final kept = await deps.viewProjects.read(id);
    if (kept == null || !_wanted) {
      return null;
    }
    await dispatchAndWait(
      ShowViewProjectAction(
        contentOf(kept),
        catalog: wyrmCatalogSchemas(),
        writes: views.projects.any((p) => p.id == id && p.writes),
        inStudio: true,
        still: still,
      ),
      notify: false,
    );
    if (_wanted) {
      dispatchSync(GoAction.push(const ViewRunRoute()), notify: false);
    }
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
