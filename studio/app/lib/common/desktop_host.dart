import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/dependencies.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/drafts/actions/guards_drafts.dart';
import 'package:business/redux/drafts/actions/select_draft_action.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/wyrm/decode/studio_contract.dart';
import 'package:business/wyrm/drafts/kept_reads.dart';
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:localization/localization.dart';
import 'package:models/view_project_content.dart';
import 'package:models/views_density.dart';
import 'package:models/workspace.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';

import '../navigation/app_router.dart';
import '../navigation/explore_action.dart';
import '../navigation/go_action.dart';
import '../navigation/view_project_actions.dart';
import 'preview_windows.dart';
import 'view_picture.dart';
import 'window.dart';

/// Studio's main window on a desktop, as its MCP server uses it
/// (ADR 0079).
final class DesktopHost implements StudioHost {
  DesktopHost(this._store, this._previews, {required this.inTray});

  final Store<AppState> _store;
  final PreviewWindows _previews;

  @override
  final bool inTray;

  /// Where the copies of `contracts/studio` are.
  static const _assets = 'assets/studio';

  @override
  Future<StudioContract> contract() async {
    Future<String> text(String name) => rootBundle.loadString('$_assets/$name');
    return studioContractOf(
      rules: await text('rules.md'),
      draftSchema: await text('draft.schema.json'),
      parts: wyrmCatalogSchemas(),
      texts: {
        'example': await text('example.a2ui.jsonl'),
        // an HTML page (ADR 0058)
        'bridge': await text('bridge.md'),
        'example_html': await text('example.html'),
      },
    );
  }

  @override
  StudioScreen get screen => switch (appRouter.current.name) {
    StudioRoute.name => .workspace,
    ViewRunRoute.name => .view,
    DraftsRoute.name => .drafts,
    ViewEditorRoute.name => .viewEditor,
    FlowEditorRoute.name => .flowEditor,
    LogInRoute.name || SplashRoute.name => .signIn,
    _ => .other,
  };

  @override
  Workspace get workspace {
    final at = appRouter
        .innerRouterOf<TabsRouter>(StudioRoute.name)
        ?.activeIndex;
    return at == null ? .explorer : Workspace.values[at];
  }

  @override
  bool get dialogOpen {
    Route<Object?>? top;
    appRouter.navigatorKey.currentState?.popUntil((route) {
      top = route;
      return true;
    });
    return top is PopupRoute || SelectDevice(_store.state).stepUp != null;
  }

  @override
  List<String> get languages => [
    for (final l in S.delegate.supportedLocales) l.languageCode,
  ];

  @override
  Future<void> open(
    StudioPlace place, {
    required bool Function() still,
  }) async {
    showStudioWindow();
    if (place case InboxPlace(:final id)
        when appRouter.current.name == DraftsRoute.name) {
      // On screen already. The window came to the front under a hand that may
      // be about to press.
      if (_store.state.drafts.selected == id) {
        _store.dispatchSync(GuardDraftsAction());
      } else {
        await _store.dispatchAndWait(SelectDraftAction.shown(id));
      }
      return;
    }
    _store.dispatchSync(GoAction.popUntilRoot());
    switch (place) {
      case WorkspacePlace(:final workspace):
        _store.dispatchSync(GoAction.workspace(workspace));
      case NodePlace(:final key):
        await _store.dispatchAndWait(ExploreAction(key));
      case ProjectPlace(:final project, :final page):
        _store.dispatchSync(GoAction.workspace(.views));
        await _store.dispatchAndWait(
          RunViewInStudioAction(project, still: still),
        );
        if (page != null && still()) {
          _store.dispatchSync(OpenViewPageAction(page, root: true));
        }
      case FlowPlace(:final id):
        _store.dispatchSync(GoAction.workspace(.flows));
        await _store.dispatchAndWait(GoAction.push(FlowEditorRoute(id: id)));
      case InboxPlace(:final id):
        await _store.dispatchAndWait(SelectDraftAction.shown(id));
        if (!still() || appRouter.current.name == DraftsRoute.name) {
          return; // too late, or the person opened it meanwhile
        }
        await _store.dispatchAndWait(GoAction.push(const DraftsRoute()));
    }
  }

  @override
  Future<void> keepInFront(String project, {required bool on}) =>
      _previews.keepInFocus(project, on: on);

  @override
  Future<Uint8List?> picture(
    ViewProjectContent project,
    String page,
    ViewsDensity density, {
    KeptReads? only,
  }) => pictureOfPage(
    _store.state,
    _store.dependencies! as AppDependencies,
    project,
    page,
    density,
    only: only,
  );
}
