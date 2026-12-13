import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:business/dependencies.dart';
import 'package:business/environment.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/store.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/wyrm/session.dart';
import 'package:business/wyrm/views/served_project.dart';
import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:localization/localization.dart';
import 'package:logging/logging.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/pages/viewer_log_in_page.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show Status, StatusCode, WyrmException;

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
    mode: ThemeMode.dark,
    locale: S.delegate.supportedLocales.first.languageCode,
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

  Future<void> _logIn(String user, String password) async {
    final id = widget.project;
    final gateway = gatewayOf(widget.base.origin);
    if (id == null || gateway == null) {
      return;
    }
    setState(() {
      _stage = _Stage.busy;
      _error = null;
    });
    final store = widget.store;
    final deps = store.dependencies! as AppDependencies;
    try {
      final signed = await const GatewayLogin().open(
        [gateway],
        user: user,
        password: password,
      );
      final session = switch (signed) {
        SignedInSession(:final session) => session,
        // An account without a role reads nothing: no project for it.
        SignedInNoRole() => null,
      };
      final bearer = session == null ? null : handoffOf(session)?.held.session;
      final served = bearer == null
          ? null
          : await fetchServedProject(widget.base, id, bearer: bearer);
      if (session == null || served == null) {
        await session?.close();
        _show(_Stage.notAvailable);
        return;
      }
      await deps.attach(session);
      await store.dispatchAndWait(
        ShowViewProjectAction(
          served.project,
          catalog: wyrmCatalogSchemas(),
          writes: served.writes,
        ),
      );
      _show(_Stage.shown);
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
    themeMode: ThemeMode.dark,
    theme: lightTheme(),
    darkTheme: darkTheme(),
    localizationsDelegates: const [
      S.delegate,
      GlobalMaterialLocalizations.delegate,
      GlobalWidgetsLocalizations.delegate,
    ],
    supportedLocales: S.delegate.supportedLocales,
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
