import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/dependencies.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/decode/studio_contract.dart';
import 'package:business/wyrm/mcp/studio_host.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:localization/localization.dart';
import 'package:models/views_density.dart';
import 'package:models/workspace.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';

import '../navigation/app_router.dart';
import '../navigation/show_place_action.dart';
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
  Future<void> open(StudioPlace place) async {
    showStudioWindow();
    await _store.dispatchAndWait(ShowPlaceAction(place));
  }

  @override
  Future<void> keepInFront(String project, {required bool on}) =>
      _previews.keepInFocus(project, on: on);

  @override
  Future<Uint8List?> picture(
    String project,
    String page,
    ViewsDensity density,
  ) => pictureOfPage(
    _store.state,
    _store.dependencies! as AppDependencies,
    project,
    page,
    density,
  );
}
