import 'dart:async';
import 'dart:ui' show PlatformDispatcher;

import 'package:async_redux/async_redux.dart';
import 'package:business/dependencies.dart';
import 'package:business/environment.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/store.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/wyrm/session.dart';
import 'package:business/wyrm/views/served_project.dart';
import 'package:business/wyrm/views/viewer_handoff.dart';
import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:localization/localization.dart';
import 'package:logging/logging.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/pages/viewer_log_in_page.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show GatewaySession, Status, StatusCode, WyrmException;

import 'common/viewer_keep.dart';
import 'connectors/step_up_dialog_connector.dart';
import 'connectors/view_preview_connector.dart';
import 'run_env.dart';

final _log = Logger('studio.viewer');

/// The viewer of published views (ADR 0057): the page Studio's own server
/// serves at `/viewer/<project id>`. It logs in on the gateway behind that
/// server with the viewer's own user (the address is the page's own), asks
/// the server for the project and shows it as a preview window does: the
/// project's frame, menu and pages, nothing of Studio. Every value and
/// action goes through the gateway with the viewer's own rights.
Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final store = newPreviewStore(
    await Environment.prod(),
    prompts: devicePrompts,
    // the browser's own: its colour scheme and its language
    mode: ThemeMode.system,
    locale: viewerLocaleOf(
      PlatformDispatcher.instance.locale.languageCode,
      [for (final l in S.delegate.supportedLocales) l.languageCode],
    ),
  );
  await (store.dependencies! as AppDependencies).warmUp();
  runApp(
    StoreProvider(
      store: store,
      child: ViewerApp(
        store: store,
        base: Uri.base,
        project: viewerProjectOf(Uri.base),
      ),
    ),
  );
}

/// The project id of the page's address: `/viewer/<id>[/...]`; null when
/// the address names none.
String? viewerProjectOf(Uri page) => switch (page.pathSegments) {
  ['viewer', final id, ...] when id.isNotEmpty => id,
  _ => null,
};

/// The language the viewer speaks: the browser's ([asked]) when Studio has
/// it, else the first of [supported].
String viewerLocaleOf(String asked, List<String> supported) =>
    supported.contains(asked) ? asked : supported.first;

/// Where the viewer is.
enum _Stage { logIn, busy, shown, notAvailable }

/// The viewer's app: the log-in, then the project, or *This view is not
/// available* when the server does not serve it to this session.
class ViewerApp extends StatefulWidget {
  const ViewerApp({
    required this.store,
    required this.base,
    required this.project,
    super.key,
  });

  /// The viewer's own store: the project shown lives there.
  final Store<AppState> store;

  /// The page's address: Studio's server, which passes `/api` to the
  /// gateway.
  final Uri base;

  /// The project to show; null: the address names none.
  final String? project;

  @override
  State<ViewerApp> createState() => _ViewerAppState();
}

class _ViewerAppState extends State<ViewerApp> {
  late _Stage _stage = widget.project == null
      ? _Stage.notAvailable
      : _Stage.logIn;
  String? _error;

  @override
  void initState() {
    super.initState();
    if (widget.project == null) {
      return;
    }
    // Studio's *Open in browser* handed a code over: it is spent at once
    // and leaves the address bar.
    if (handoffCodeOf(widget.base) case final code?) {
      dropViewerFragment();
      _stage = _Stage.busy;
      unawaited(_takeOver(code));
      return;
    }
    // A reload of the page carries the session of this tab on.
    if (heldSessionOf(readViewerKeep()) case final held?) {
      _stage = _Stage.busy;
      unawaited(_resume(held));
    }
  }

  Future<void> _takeOver(String code) async {
    GatewaySession? held;
    try {
      held = await fetchHandoff(widget.base, code);
    } on Object catch (e) {
      _log.info('viewer: the handoff failed: ${e.runtimeType}');
    }
    // A code that is used or too old: the tab's own session, else log in.
    held ??= heldSessionOf(readViewerKeep());
    if (held == null) {
      _show(_Stage.logIn);
      return;
    }
    await _resume(held);
  }

  Future<void> _resume(GatewaySession held) async {
    final gateway = gatewayOf(widget.base.origin);
    if (gateway == null) {
      return;
    }
    try {
      final session = await const GatewayLogin().resume(
        GatewayHandoff(base: gateway, held: held),
      );
      // The gateway still knows it; else the log-in, not "not available".
      await session.identity();
      await _open(session);
    } on Object catch (e) {
      _log.info('viewer: the kept session did not carry on: ${e.runtimeType}');
      writeViewerKeep(null);
      _show(_Stage.logIn);
    }
  }

  Future<void> _logIn(String user, String password) async {
    final gateway = gatewayOf(widget.base.origin);
    if (widget.project == null || gateway == null) {
      return;
    }
    setState(() {
      _stage = _Stage.busy;
      _error = null;
    });
    try {
      final signed = await const GatewayLogin().open(
        [gateway],
        user: user,
        password: password,
      );
      switch (signed) {
        case SignedInSession(:final session):
          await _open(session);
        // An account without a role reads nothing: no project for it.
        case SignedInNoRole(:final session):
          await session.close();
          _show(_Stage.notAvailable);
      }
    } on WyrmException catch (e) {
      _show(
        _Stage.logIn,
        error: e.status == StatusCode.of(Status.permissionDenied)
            ? S.current.wrongPassword
            : S.current.cannotReachGateway,
      );
    } on Object catch (e) {
      // never the error's text: it may hold the request
      _log.warning('viewer: the log-in failed: ${e.runtimeType}');
      _show(_Stage.logIn, error: S.current.cannotReachGateway);
    }
  }

  /// Shows the project with [session], or *not available* when Studio
  /// does not serve it to this session.
  Future<void> _open(WyrmSession session) async {
    final id = widget.project;
    final held = handoffOf(session)?.held;
    final served = id == null || held == null
        ? null
        : await fetchServedProject(widget.base, id, bearer: held.session);
    if (held == null || served == null) {
      writeViewerKeep(null);
      await session.close();
      _show(_Stage.notAvailable);
      return;
    }
    final store = widget.store;
    await (store.dependencies! as AppDependencies).attach(session);
    await store.dispatchAndWait(
      ShowViewProjectAction(
        served.project,
        catalog: wyrmCatalogSchemas(),
        writes: served.writes,
      ),
    );
    writeViewerKeep(heldSessionText(held));
    _show(_Stage.shown);
  }

  void _show(_Stage stage, {String? error}) {
    if (mounted) {
      setState(() {
        _stage = stage;
        _error = error;
      });
    }
  }

  @override
  Widget build(BuildContext context) => MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: lightTheme(),
    darkTheme: darkTheme(),
    localizationsDelegates: const [
      S.delegate,
      GlobalMaterialLocalizations.delegate,
      GlobalWidgetsLocalizations.delegate,
    ],
    supportedLocales: S.delegate.supportedLocales,
    locale: Locale(widget.store.state.language.locale),
    home: switch (_stage) {
      _Stage.logIn || _Stage.busy => ViewerLogInPage(
        vm: ViewerLogInVm(
          busy: _stage == _Stage.busy,
          error: _error,
          onLogIn: (user, password) => unawaited(_logIn(user, password)),
        ),
      ),
      _Stage.shown => const Stack(
        children: [
          Positioned.fill(child: ViewPreviewConnector()),
          Positioned.fill(child: StepUpDialogConnector()),
        ],
      ),
      _Stage.notAvailable => const ViewerNotAvailable(),
    },
  );
}
