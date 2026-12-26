import 'package:async_redux/async_redux.dart';
import 'package:business/dependencies.dart';
import 'package:business/environment.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/store.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/redux/views/actions/update_view_project_action.dart';
import 'package:business/wyrm/access_token.dart';
import 'package:business/wyrm/decode/preview_handoff.dart';
import 'package:business/wyrm/discovery.dart';
import 'package:business/wyrm/session.dart';
import 'package:desktop_multi_window/desktop_multi_window.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart'
    show IMapConst;
import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:localization/localization.dart';
import 'package:logging/logging.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/preview_call.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:ui/views/view_preview.dart';
import 'package:window_manager/window_manager.dart';

import 'common/preview_menu.dart';
import 'common/window.dart';
import 'connectors/artifact_scope_connector.dart';
import 'connectors/step_up_dialog_connector.dart';
import 'connectors/view_preview_connector.dart';
import 'run_env.dart';

/// The first argument the engine of a `desktop_multi_window` window gets:
/// `[multiWindowArgument, <window id>, <its arguments>]`.
const multiWindowArgument = 'multi_window';

final _log = Logger('studio.preview');

/// A project's preview window (docs/studio.md §7.9): an engine of its own
/// (owner, 2026-12-02), with a store of its own and no settings file.
/// It asks the main engine for the project [projectId] and the session in
/// use, carries the session on, shows the project's home page and lets the
/// session go when the main engine says the window closed.
Future<void> runPreview(Environment env, String projectId) async {
  WidgetsFlutterBinding.ensureInitialized();
  const main = WindowMethodChannel(
    previewChannel,
    mode: ChannelMode.unidirectional,
  );
  final Object? answer;
  try {
    answer = await main.invokeMethod<Object?>(
      PreviewCall.handoff.wire,
      projectId,
    );
  } on Object catch (e) {
    _log.warning('preview $projectId: no answer from Studio: $e');
    runApp(const _NoPreview());
    return;
  }
  final handoff = previewHandoffOf(answer).orWarn('preview $projectId');
  if (handoff == null) {
    runApp(const _NoPreview());
    return;
  }
  setUpPreviewMenu(projectId, focused: handoff.focused);
  // The window has no title bar (macOS): its top bar moves it.
  if (handoff.window case final id?) {
    if (WindowManager.instance.get(id) case final window?) {
      attachPreviewWindow(window);
    }
  }

  final store = newPreviewStore(
    env,
    prompts: devicePrompts,
    mode: handoff.mode,
    locale: handoff.locale,
  );
  final deps = store.dependencies! as AppDependencies;
  await deps.warmUp();
  final login = GatewayLogin(
    trust: () => GatewayTrust(
      const IMapConst({}),
      MemoryAccessTokens({handoff.gateway.base.origin: ?handoff.access}),
    ).plus([?handoff.pin]),
  );
  try {
    await deps.attach(await login.resume(handoff.gateway));
  } on Object catch (e) {
    _log.warning('preview $projectId: the session did not carry on: $e');
    runApp(const _NoPreview());
    return;
  }
  await store.dispatchAndWait(
    ShowViewProjectAction(
      handoff.project,
      catalog: wyrmCatalogSchemas(),
      writes: handoff.writes,
    ),
  );

  final window = await WindowController.fromCurrentEngine();
  await window.setWindowMethodHandler((call) async {
    switch (PreviewCall.fromWire(call.method)) {
      case .stop:
        await deps.detach();
      case .project:
        // The views lab edited the project: the documents that read
        // replace the ones shown, the page on screen stays.
        final project = viewProjectContentOf(
          call.arguments,
        ).orWarn('preview $projectId');
        if (project != null) {
          await store.dispatchAndWait(UpdateViewProjectAction(project));
        }
      case .handoff || .focus || null:
        break;
    }
    return null;
  });

  runApp(
    StoreProvider(
      store: store,
      child: ArtifactScopeConnector(
        bridge: deps.artifactBridge,
        child: const PreviewApp(),
      ),
    ),
  );
}

/// The preview window's app: the theme and language it was handed, the
/// project (its own frame, menu and pages: nothing of Studio), and the
/// confirmation of a write of the project's that the gateway asks for.
class PreviewApp extends StatelessWidget {
  const PreviewApp({super.key});

  @override
  Widget build(BuildContext context) => StoreConnector<AppState, _Vm>(
    debug: this,
    vm: () => _Factory(this),
    builder: (context, vm) => MaterialApp(
      debugShowCheckedModeBanner: false,
      themeMode: vm.mode,
      theme: lightTheme(),
      darkTheme: darkTheme(),
      localizationsDelegates: const [
        S.delegate,
        GlobalMaterialLocalizations.delegate,
        GlobalWidgetsLocalizations.delegate,
      ],
      supportedLocales: S.delegate.supportedLocales,
      locale: Locale(vm.locale),
      home: const Stack(
        children: [
          Positioned.fill(child: ViewPreviewConnector()),
          Positioned.fill(child: StepUpDialogConnector()),
        ],
      ),
    ),
  );
}

class _Factory extends VmFactory<AppState, PreviewApp, _Vm> with Selectors {
  _Factory(super._connector);

  @override
  _Vm fromStore() => _Vm(mode: theme.mode, locale: language.locale);
}

class _Vm extends Vm {
  _Vm({required this.mode, required this.locale})
    : super(equals: [mode, locale]);

  final ThemeMode mode;
  final String locale;
}

/// What a preview window shows when it got nothing to show: the session
/// ended, or the project is no longer kept.
class _NoPreview extends StatelessWidget {
  const _NoPreview();

  @override
  Widget build(BuildContext context) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: darkTheme(),
    localizationsDelegates: const [
      S.delegate,
      GlobalMaterialLocalizations.delegate,
      GlobalWidgetsLocalizations.delegate,
    ],
    supportedLocales: S.delegate.supportedLocales,
    home: const PreviewGone(),
  );
}
