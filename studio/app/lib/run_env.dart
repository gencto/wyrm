import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/dependencies.dart';
import 'package:business/environment.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/store.dart';
import 'package:business/redux/studio_mcp/actions/start_studio_mcp_action.dart';
import 'package:business/wyrm/device_keys.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:pro_pretty_logging/pro_pretty_logging.dart';
import 'package:ui/models/unlock_prompts.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';

import 'app.dart';
import 'common/app_store.dart';
import 'common/blocking_actions.dart';
import 'common/desktop_host.dart';
import 'common/preview_windows.dart';
import 'common/tray.dart';
import 'common/viewer_root.dart';
import 'common/window.dart';
import 'connectors/artifact_scope_connector.dart';
import 'faults.dart';
import 'navigation/app_router.dart';
import 'start_fault_app.dart';

bool get isDesktop =>
    [
      TargetPlatform.windows,
      TargetPlatform.macOS,
      TargetPlatform.linux,
    ].contains(defaultTargetPlatform) &&
    !kIsWeb;

/// The words of the device key's OS prompts: `ui`'s, for `business`.
const DevicePrompts devicePrompts = _UiPrompts();

final class _UiPrompts implements DevicePrompts {
  const _UiPrompts();

  @override
  String unlock(String site, String user) => promptUnlock(site, user);

  @override
  String enable(String site, String user) => promptEnable(site, user);

  @override
  String confirm(String site) => promptConfirm(site);
}

/// Starts Studio on [env]. [onStore] is handed the store once it is made:
/// the live drivers (test_driver/) step through it. [settings] is where they
/// keep Studio's settings, away from the person's own.
Future<void> runEnv(
  Environment env, {
  @visibleForTesting void Function(Store<AppState> store)? onStore,
  @visibleForTesting String? settings,
}) async {
  WidgetsFlutterBinding.ensureInitialized();

  SystemChrome.setSystemUIOverlayStyle(
    const SystemUiOverlayStyle(
      statusBarColor: Colors.white,
      statusBarBrightness: Brightness.dark,
    ),
  );

  prettyLogging(enable: kDebugMode);

  // Studio's own settings do not open: the start screen, and nothing else
  // of the app (docs/design/specs/errors.md §6). Fresh settings start it
  // again from here.
  final Store<AppState> store;
  try {
    store = await createStore(
      env,
      prompts: devicePrompts,
      directory: settings,
      // the barrier's list keeps up with the mixin (debug builds)
      actionObservers: [BlockingActionCheck()],
      // the viewer Studio shares (ADR 0057), when this build has one
      viewerRoot: viewerRoot(),
      // what a draft of the inbox is checked against (ADR 0058)
      viewCatalog: wyrmCatalogSchemas(),
    );
  } on StorageFault catch (fault) {
    debugPrint('settings did not open: $fault');
    if (isDesktop) {
      setUpPlainWindow();
    }
    runApp(StartFaultApp(fault: fault, onFresh: () => runEnv(env)));
    return;
  }

  installFaultHooks(store);
  onStore?.call(store);

  await (store.dependencies! as AppDependencies).warmUp();

  final appRouter = createAppRouter(store);

  // ExceptionDialog sits above the router's Navigator (in the MaterialApp
  // builder), so its dialogs need a context *inside* the Navigator. Hand
  // async_redux the router's navigator key so it can find one.
  NavigateAction.setNavigatorKey(appRouter.navigatorKey);

  // Re-run the auth guard whenever the logged-in state flips, so login/logout
  // bounces the user to the right area — the auto_route analogue of
  // go_router's `refreshListenable`.
  final routerConfig = appRouter.config(
    reevaluateListenable: ReevaluateListenable.stream(
      // The same selector the guard decides on, so the two cannot drift.
      // Only a session that ends moves the router by itself: after a log-in
      // the log-in page still shows the offer of a device key and the
      // welcome (unlock-discover.md §2, login.md §5) and leaves for Studio
      // itself when they are done.
      store.onChange
          .map((state) => SelectSession(state).isAvailable)
          .distinct()
          .where((available) => !available),
    ),
  );

  if (isDesktop) {
    // Closing the window keeps Studio in the system tray, with the
    // workspaces and the kept projects' previews in its menu
    // (docs/studio.md §7.9; owner, 2026-12-02).
    final previews = PreviewWindows(store);
    await previews.install();
    final tray = await StudioTray.install(store, previews);
    setUpWindow(store, inTray: tray != null);
    // Studio's own MCP server (ADR 0079): off until the person turns it on
    await store.dispatchAndWait(
      StartStudioMcpAction(
        DesktopHost(store, previews, inTray: tray != null),
      ),
    );
  }

  runApp(
    StoreProvider(
      store: store,
      child: AppStore(
        store: store,
        child: ArtifactScopeConnector(
          bridge: (store.dependencies! as AppDependencies).artifactBridge,
          child: AppConnector(routerConfig: routerConfig),
        ),
      ),
    ),
  );
}
