import 'dart:async';
import 'dart:ui' show PlatformDispatcher;

import 'package:async_redux/async_redux.dart';
import 'package:business/dependencies.dart';
import 'package:business/environment.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/store.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/wyrm/session.dart';
import 'package:business/wyrm/sign_in.dart';
import 'package:business/wyrm/sso.dart';
import 'package:business/wyrm/views/viewer_host.dart';
import 'package:business/wyrm/views/viewer_place.dart';
import 'package:flutter_localizations/flutter_localizations.dart'
    show GlobalWidgetsLocalizations;
import 'package:localization/localization.dart';
import 'package:logging/logging.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/sign_in_method.dart';
import 'package:ui/buttons/sso_button.dart';
import 'package:ui/pages/viewer_log_in_page.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:wyrm_client/wyrm_client.dart'
    show
        GatewaySession,
        SignInOption,
        Status,
        StatusCode,
        WyrmException,
        viewerReturn;

import 'common/viewer_keep.dart';
import 'connectors/artifact_scope_connector.dart';
import 'connectors/step_up_dialog_connector.dart';
import 'connectors/view_preview_connector.dart';
import 'mappers/icon_mappers.dart';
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
  final page = Uri.base;
  final landing = ViewerLanding.of(
    page,
    kept: ViewerSignIn.of(readViewerKeep(.signIn)),
  );
  // A one-time code of the address (Studio's, or of a company sign-in)
  // leaves it and the browser's history before anything is asked.
  if (landing.project case final id? when page.hasFragment || page.hasQuery) {
    showViewerPath(viewerProjectPath(id));
  } else if (page.path == viewerSsoPath) {
    showViewerPath(viewerSsoPath);
  }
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
      child: ArtifactScopeConnector(
        bridge: (store.dependencies! as AppDependencies).artifactBridge,
        child: ViewerApp(
          store: store,
          host: ViewerHost(page),
          landing: landing,
        ),
      ),
    ),
  );
}

/// The language the viewer speaks: the browser's ([asked]) when Studio has
/// it, else the first of [supported].
String viewerLocaleOf(String asked, List<String> supported) =>
    supported.contains(asked) ? asked : supported.first;

/// Where the viewer is.
enum _Stage { logIn, busy, shown, notAvailable, ended }

/// The viewer's app: the log-in, then the project, or *This view is not
/// available* when the server does not serve it to this session.
class ViewerApp extends StatefulWidget {
  const ViewerApp({
    required this.store,
    required this.host,
    required this.landing,
    this.login = const GatewayLogin(),
    this.newPkce = SsoPkce.random,
    this.leave = leaveViewerFor,
    super.key,
  });

  /// The viewer's own store: the project shown lives there.
  final Store<AppState> store;

  /// Studio's server, which passes `/api` to the gateway.
  final ViewerHost host;

  /// What the page's address said.
  final ViewerLanding landing;
  final WyrmLogin login;
  final ValueGetter<SsoPkce> newPkce;

  /// Sends the browser to the identity provider.
  final ValueChanged<Uri> leave;

  @override
  State<ViewerApp> createState() => _ViewerAppState();
}

class _ViewerAppState extends State<ViewerApp> {
  late _Stage _stage = widget.landing.project == null
      ? _Stage.notAvailable
      : _Stage.logIn;
  String? _error;

  /// The gateway's name and the company sign-ins that can come back here.
  var _site = '';
  List<SignInMethod> _methods = const [];
  String? _server;

  /// The method whose sign-in is starting.
  String? _starting;

  GatewayAddress? get _gateway => gatewayOf(widget.host.base.origin);

  @override
  void initState() {
    super.initState();
    final landing = widget.landing;
    if (landing.project == null) {
      return;
    }
    unawaited(_loadMethods());
    // Studio's *Open in browser* handed a code over: it is spent at once.
    if (landing.handoff case final code?) {
      _stage = _Stage.busy;
      unawaited(_takeOver(code));
      return;
    }
    // Back from the identity provider.
    if ((landing.signIn, landing.code) case (final signIn?, final code?)) {
      writeViewerKeep(.signIn, null);
      _stage = _Stage.busy;
      unawaited(_finishSignIn(signIn, code));
      return;
    }
    // A reload of the page carries the session of this tab on.
    if (KeptViewerSession.of(readViewerKeep(.session)) case final kept?) {
      _stage = _Stage.busy;
      unawaited(_resume(kept));
    }
  }

  /// The company sign-ins this page can offer: the gateway's, when it
  /// knows this server and sends browsers back to it.
  Future<void> _loadMethods() async {
    final gateway = _gateway;
    if (gateway == null) {
      return;
    }
    final info = await widget.login.info(gateway);
    final methods = [
      for (final o in info?.signIn ?? const <SignInOption>[])
        if (o.kind == .oidc) signInMethodOf(o),
    ];
    if (info == null || !info.features.viewers || methods.isEmpty) {
      return;
    }
    // The server's word, never the address's: it alone knows its record.
    final server = await widget.host.server();
    if (mounted && server != null) {
      setState(() {
        _site = info.site;
        _server = server;
        _methods = methods;
      });
    }
  }

  Future<void> _takeOver(String code) async {
    GatewaySession? held;
    try {
      held = await widget.host.takeHandoff(code);
    } on Object catch (e) {
      _log.info('viewer: the handoff failed: ${e.runtimeType}');
    }
    // A code that is used or too old: the tab's own session, else log in.
    final kept = held == null
        ? KeptViewerSession.of(readViewerKeep(.session))
        : KeptViewerSession(held: held, cut: false);
    if (kept == null) {
      _show(_Stage.logIn);
      return;
    }
    await _resume(kept);
  }

  Future<void> _resume(KeptViewerSession kept) async {
    try {
      // The gateway still knows it; else the log-in, not "not available".
      await _open(await widget.host.resume(kept.held));
    } on Object catch (e) {
      _log.info('viewer: the kept session did not carry on: ${e.runtimeType}');
      final gone =
          e is WyrmException && e.status == StatusCode.of(.permissionDenied);
      if (!gone && kept.cut) {
        // It may still hold: a reload tries it again.
        _show(_Stage.logIn, error: S.current.cannotReachGateway);
        return;
      }
      writeViewerKeep(.session, null);
      _show(kept.cut ? _Stage.ended : _Stage.logIn);
    }
  }

  Future<void> _logIn(String user, String password) async {
    final gateway = _gateway;
    if (gateway == null) {
      return;
    }
    _show(_Stage.busy);
    try {
      await _signed(
        await widget.login.open([gateway], user: user, password: password),
      );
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

  /// Starts the company sign-in [id]: the tab keeps the attempt and the
  /// verifier, and the browser goes to the identity provider.
  Future<void> _startSignIn(String id) async {
    final gateway = _gateway;
    final (server, project) = (_server, widget.landing.project);
    final method = _methods.where((m) => m.id == id).firstOrNull;
    if (gateway == null ||
        server == null ||
        project == null ||
        method == null ||
        _starting != null) {
      return;
    }
    setState(() {
      _starting = id;
      _error = null;
    });
    final pkce = widget.newPkce();
    try {
      final started = await widget.login.ssoStart(
        gateway,
        id,
        returnTo: Uri.parse(viewerReturn(server)),
        viewerName: widget.host.base.host,
        challenge: pkce.challenge,
      );
      final url = signInPageOf(started.url);
      if (url == null) {
        _show(_Stage.logIn, error: S.current.viewerSsoFailed);
        return;
      }
      writeViewerKeep(
        .signIn,
        ViewerSignIn(
          attempt: started.attempt,
          verifier: pkce.verifier,
          project: project,
          site: _site,
          label: method.label,
        ).text,
      );
      widget.leave(url);
    } on WyrmException catch (e) {
      _show(_Stage.logIn, error: _signInError(e, _site, method.label));
    } on Object catch (e) {
      _log.warning('viewer: the sign-in did not start: ${e.runtimeType}');
      _show(_Stage.logIn, error: S.current.cannotReachGateway);
    } finally {
      if (mounted) {
        setState(() => _starting = null);
      }
    }
  }

  /// The session of the finished sign-in [signIn].
  Future<void> _finishSignIn(ViewerSignIn signIn, String code) async {
    final gateway = _gateway;
    if (gateway == null) {
      return;
    }
    try {
      await _signed(
        await widget.login.ssoOpen(
          gateway,
          attempt: signIn.attempt,
          code: code,
          verifier: signIn.verifier,
        ),
      );
    } on WyrmException catch (e) {
      _show(_Stage.logIn, error: _signInError(e, signIn.site, signIn.label));
    } on Object catch (e) {
      _log.warning('viewer: the sign-in did not end: ${e.runtimeType}');
      _show(_Stage.logIn, error: S.current.cannotReachGateway);
    }
  }

  static String _signInError(WyrmException e, String site, String label) {
    if (e.viewerRefusal == .viewerReturn) {
      return S.current.viewerSsoReturn;
    }
    return switch (LoginRefused.of(e).failure) {
      .ssoCancelled => S.current.signInSsoCancelled,
      .ssoRefused => S.current.signInSsoRefused(site, label),
      .idpUnreachable => S.current.signInIdpDown(site, label),
      .unreachable => S.current.cannotReachGateway,
      _ => S.current.viewerSsoFailed,
    };
  }

  Future<void> _signed(SignedIn signed) async {
    switch (signed) {
      case SignedInSession(:final session):
        await _open(session);
      // An account without a role reads nothing: no project for it.
      case SignedInNoRole(:final session):
        await session.close();
        _show(_Stage.notAvailable);
    }
  }

  /// Shows the project with [session], or *not available* when Studio
  /// does not serve it to this session. Throws when the gateway does not
  /// know the session.
  Future<void> _open(WyrmSession session) async {
    final cut = (await session.identity()).viewer;
    final id = widget.landing.project;
    final held = widget.host.heldBy(session);
    final served =
        id == null || held == null || (cut != null && cut.project != id)
        ? null
        : await widget.host.project(id, bearer: held.session);
    if (held == null || served == null) {
      writeViewerKeep(.session, null);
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
        writes: served.writes && (cut?.write ?? true),
        servedInBrowser: served.artifacts,
      ),
    );
    writeViewerKeep(
      .session,
      KeptViewerSession(held: held, cut: cut != null).text,
    );
    _show(_Stage.shown);
    unawaited(_watchEnd(session, cut: cut != null));
  }

  /// The gateway ended [session]: the page says so instead of standing
  /// still on the last values.
  Future<void> _watchEnd(WyrmSession session, {required bool cut}) async {
    await session.ended;
    writeViewerKeep(.session, null);
    _show(cut ? _Stage.ended : _Stage.logIn);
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
          methods: [
            for (final m in _methods)
              SsoButtonVm(
                id: m.id,
                label: S.current.signInContinueWith(m.label),
                icon: m.mark.icon,
                busy: _starting == m.id,
              ),
          ],
          onMethod: (id) => unawaited(_startSignIn(id)),
        ),
      ),
      _Stage.shown => const Stack(
        children: [
          Positioned.fill(child: ViewPreviewConnector()),
          Positioned.fill(child: StepUpDialogConnector()),
        ],
      ),
      _Stage.notAvailable => const ViewerNotAvailable(),
      _Stage.ended => ViewerSessionEnded(onLogIn: () => _show(_Stage.logIn)),
    },
  );
}
