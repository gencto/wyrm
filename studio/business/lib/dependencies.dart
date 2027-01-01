import 'dart:async';
import 'dart:io';

import 'package:async_redux/async_redux.dart';
import 'package:device_key/device_key.dart';
import 'package:flutter/foundation.dart' show kIsWeb;
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:models/step_up_deed.dart';
import 'package:models/step_up_line.dart';
import 'package:models/studio_error.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'common/latest.dart';
import 'common/text_clipboard.dart';
import 'redux/app_state.dart';
import 'redux/assistant/actions/set_reads_projects_action.dart';
import 'redux/device/actions/show_step_up_action.dart';
import 'redux/services/access_watch/access_watch.dart';
import 'redux/services/access_watch/access_watch_dispatcher.dart';
import 'redux/services/agent_tasks/agent_tasks.dart';
import 'redux/services/agent_tasks/agent_tasks_dispatcher.dart';
import 'redux/services/answer_cache/answer_cache.dart';
import 'redux/services/answer_cache/answer_cache_dispatcher.dart';
import 'redux/services/artifact_bridge/artifact_bridge.dart';
import 'redux/services/artifact_bridge/artifact_bridge_dispatcher.dart';
import 'redux/services/connectivity/connectivity.dart';
import 'redux/services/connectivity/connectivity_dispatcher.dart';
import 'redux/services/draft_bridge/draft_bridge_dispatcher.dart';
import 'redux/services/flow_preview/flow_preview.dart';
import 'redux/services/flow_preview/flow_preview_dispatcher.dart';
import 'redux/services/flow_watch/flow_watch.dart';
import 'redux/services/flow_watch/flow_watch_dispatcher.dart';
import 'redux/services/gateway_browser/gateway_browser.dart';
import 'redux/services/gateway_browser/gateway_browser_dispatcher.dart';
import 'redux/services/idle_lock/idle_lock.dart';
import 'redux/services/idle_lock/idle_lock_dispatcher.dart';
import 'redux/services/live_lists/live_lists.dart';
import 'redux/services/live_lists/live_lists_dispatcher.dart';
import 'redux/services/live_values/live_values.dart';
import 'redux/services/live_values/live_values_dispatcher.dart';
import 'redux/services/rights/rights.dart';
import 'redux/services/rights/rights_dispatcher.dart';
import 'redux/services/sso_return/sso_return.dart';
import 'redux/services/sso_return/sso_return_dispatcher.dart';
import 'redux/services/studio_mcp/studio_mcp.dart';
import 'redux/services/studio_mcp/studio_mcp_dispatcher.dart';
import 'redux/services/traffic/traffic.dart';
import 'redux/services/traffic/traffic_dispatcher.dart';
import 'redux/services/tree_watch/tree_watch.dart';
import 'redux/services/tree_watch/tree_watch_dispatcher.dart';
import 'redux/services/view_bridge/view_bridge.dart';
import 'redux/services/view_bridge/view_bridge_dispatcher.dart';
import 'redux/services/viewer_share/viewer_share.dart';
import 'redux/services/viewer_share/viewer_share_dispatcher.dart';
import 'redux/services/wyrm_connection/wyrm_connection.dart';
import 'redux/services/wyrm_connection/wyrm_connection_dispatcher.dart';
import 'redux/site/actions/reload_shown_action.dart';
import 'redux/views/actions/set_view_share_action.dart';
import 'redux/views/actions/set_view_share_network_action.dart';
import 'redux/views/actions/set_view_share_port_action.dart';
import 'wyrm/access_token.dart';
import 'wyrm/decode/preview_handoff.dart';
import 'wyrm/device_keys.dart';
import 'wyrm/discovery.dart';
import 'wyrm/failures.dart';
import 'wyrm/mcp/mcp_keys.dart';
import 'wyrm/mcp/tools/studio_tools.dart';
import 'wyrm/session.dart';
import 'wyrm/sso.dart';
import 'wyrm/step_up.dart';
import 'wyrm/studio_calls.dart';
import 'wyrm/views/served_project.dart';
import 'wyrm/views/view_access.dart';
import 'wyrm/views/view_projects.dart';

/// The time now, as [AppDependencies.clock] gives it.
typedef Clock = DateTime Function();

/// The folder of the file Studio keeps its settings in: its keys are files
/// beside the settings and never in them. Null: there is no such folder.
/// Settings in memory have no file, and in a browser ([web]) their `path`
/// names a database of the browser, where `dart:io` has no file system
/// (`File.parent` already throws there).
String? settingsFolder(BaseKeyValueStorage settings, {bool web = kIsWeb}) =>
    switch (settings) {
      KeyValueStorage(:final path?) when !web => File(path).parent.path,
      _ => null,
    };

/// Container for the app's injected services, one instance per [Store].
///
/// Wired via the store's `dependencies` factory, which receives the store — so
/// services that need to dispatch (like connectivity) are built here without a
/// circular dependency. Services are lazy (`late final`); [warmUp] runs the
/// async setup the synchronous factory can't do itself.
///
/// Access it from actions via the `deps` getter on the base `Action`.
class AppDependencies {
  AppDependencies(
    this._store,
    this.settings, {
    required this.prompts,
    this._login,
    AccessTokens? accessTokens,
    this._deviceKey,
    GatewayInfoReader? gatewayInfo,
    this._browser,
    this.browseDuration = browseFor,
    this.clock = DateTime.now,
    this.clipboard = const SystemClipboard(),
    this.webBrowser = const SystemBrowser(),
    this._ssoChannel,
    this.newPkce = SsoPkce.random,
    this.accessWait = const Duration(seconds: 25),
    this.accessRetry = const Duration(seconds: 5),
    StudioCalls? studioCalls,
    this.viewerRoot,
    this.viewCatalog = const {},
  }) : accessTokens =
           accessTokens ??
           // beside Studio's settings and never in them
           switch (settingsFolder(settings)) {
             final folder? => FileAccessTokens(folder),
             null => MemoryAccessTokens(),
           },
       studioCalls = studioCalls ?? StudioCalls(),
       gatewayInfo = gatewayInfo ?? const HttpInfoReader();

  /// The directory of the viewer's web build that Studio shares
  /// (ADR 0057); null: this build has none.
  final String? viewerRoot;

  /// The catalog of `ui` (part name → the JSON schema of its properties):
  /// a draft is checked against it before anything shows it (ADR 0058).
  /// Empty: no draft is taken.
  final Map<String, Object> viewCatalog;

  /// The DNS-SD side of the browse; bonsoir when null.
  final GatewayBrowserBackend? _browser;

  /// How long one browse lasts.
  final Duration browseDuration;

  /// The words of the OS prompts of the device key: `ui`'s, from `app`.
  final DevicePrompts prompts;

  /// How a found gateway's `/api/info` is read (ADR 0050). Tests pass a
  /// fake.
  final GatewayInfoReader gatewayInfo;

  /// The system clipboard (the flow editor's copy and paste); tests pass
  /// a fake.
  final TextClipboard clipboard;

  /// Opens the company's sign-in page in the system browser (ADR 0060);
  /// tests pass a fake.
  final BrowserOpener webBrowser;

  /// How a finished browser sign-in comes back; the platform's when null.
  final SsoReturnChannel? _ssoChannel;

  /// A new PKCE pair for a browser sign-in, from the system's secure
  /// random source; a test gives a fixed one.
  final SsoPkce Function() newPkce;

  /// The browser sign-in in flight, or null: none, or cancelled. Kept
  /// here and not in the state: the verifier is a secret until the
  /// exchange.
  SsoFlight? sso;

  /// Ends the browser sign-in in flight, when there is one: the verifier
  /// is forgotten and nothing listens for a return. Every way a session
  /// ends or begins comes here ([detach], `signedInState`), and so does
  /// *Cancel*; `ssoAttempt` is the caller's to clear, with its own state.
  Future<void> endSso() async {
    sso = null;
    await ssoReturn.stop();
  }

  /// How long the gateway may hold one read of an access request (its own
  /// bound is 25 s), and the pause after a read that failed.
  final Duration accessWait;
  final Duration accessRetry;

  /// The assistant's calls to this run of Studio (ADR 0058).
  final StudioCalls studioCalls;

  /// The long poll of the access request of an account without a role.
  late final accessWatch = AccessWatchService(
    listener: AccessWatchDispatcher(store: _store),
    wait: accessWait,
    retry: accessRetry,
  );

  RolelessSession? _roleless;

  /// The session of an account that has no role yet (ADR 0060 decision
  /// 5), kept while the no-role screen shows; null otherwise.
  RolelessSession? get roleless => _roleless;

  /// Keeps [session] as the one without a role and follows its access
  /// request; closes the one it replaces.
  Future<void> keepRoleless(RolelessSession session) async {
    final old = _roleless;
    _roleless = session;
    accessWatch.watch(session);
    if (old != null && !identical(old, session)) {
      await old.close();
    }
  }

  /// Forgets the session without a role and closes it unless it [entered]
  /// (its gateway session then lives on as the one attached).
  Future<void> dropRoleless({bool entered = false}) async {
    final old = _roleless;
    _roleless = null;
    accessWatch.stop();
    if (!entered) {
      await old?.close();
    }
  }

  /// The time now: when a history is read and from when (a test sets its
  /// own, so a range drawn from it is the same on every machine).
  final Clock clock;

  /// The order of the reads that may be started again before they answered
  /// (the links of a site, a flow's load): the newest one's answer stays.
  final latest = Latest();

  final Store<AppState> _store;

  /// Storage backend, opened once in run_env and shared with the Persistor.
  ///
  /// Typed on the interface, not on `KeyValueStorage`: the concrete adapter
  /// reaches path_provider, so a consumer naming it cannot be built without a
  /// Flutter binding and a real file.
  final BaseKeyValueStorage settings;

  final WyrmLogin? _login;

  /// How a session is opened. Tests pass a fake.
  late final WyrmLogin login = _login ?? GatewayLogin(trust: () => trust);

  /// The service tokens for gateways behind Cloudflare Access (ADR 0080).
  final AccessTokens accessTokens;

  /// What a connection to a gateway trusts and shows, now.
  GatewayTrust get trust =>
      GatewayTrust(_store.state.discovery.pins, accessTokens);

  final DeviceKey? _deviceKey;

  /// The key the OS keeps behind its biometric prompt (ADR 0050): the
  /// platform's own, or `NoDeviceKey` where there is none. Tests pass a
  /// `FakeDeviceKey`. Nothing else in Studio calls the OS for it.
  late final DeviceKey deviceKey = _deviceKey ?? DeviceKey();

  /// Which device key is whose on this computer, and their choices.
  late final deviceRecords = DeviceRecords(settings);

  /// The view projects Studio keeps on this computer (docs/studio.md §7.9).
  late final viewProjects = ViewProjects(settings);

  /// The inbox of what assistants propose (ADR 0058), as it is kept.
  late final drafts = Drafts(settings);

  /// What a preview window of the kept project [id] is handed
  /// (docs/studio.md §7.9): the project (as the views lab holds it when
  /// the lab has it, unsaved edits included), the session in use, the CA
  /// pinned for its gateway, the theme and language on screen. Null when
  /// nobody is logged in, the session is not a gateway's, or no project
  /// [id] is kept.
  Future<PreviewHandoff?> previewHandoff(String id) async {
    final session = _session;
    final gateway = session == null ? null : handoffOf(session);
    final kept = await viewProjects.read(id);
    if (gateway == null || kept == null) {
      return null;
    }
    final state = _store.state;
    final lab = SelectViews(state).labProject;
    return PreviewHandoff(
      project: lab != null && lab.id == id ? lab : contentOf(kept),
      gateway: gateway,
      pin: state.discovery.pins[gateway.base.origin],
      access: accessTokens.read(gateway.base.origin),
      mode: state.theme.mode,
      locale: state.language.locale,
      writes: state.views.projects.any((p) => p.id == id && p.writes),
    );
  }

  WyrmSession? _session;
  StepUpSession? _guarded;

  /// The logged-in gateway session, or null before a login. Its writes and
  /// user changes meet the step-up (ADR 0050 §1.3).
  WyrmSession? get session => _guarded;

  /// The session as the gateway gave it, without the step-up.
  WyrmSession? get rawSession => _session;

  /// The broker API of the session (docs/studio.md §5.3). Throws a `reach`
  /// error when nobody is logged in: an action that a log out overtook fails
  /// with it, and `Action.wrapError` shows it to nobody.
  WyrmApi get wyrm =>
      _guarded?.api ??
      (throw StudioException(
        const StudioError(
          kind: ErrorKind.reach,
          hint: ErrorHint.notConnected(),
        ),
      ));

  /// Keeps [session] as the one in use and points every service at it;
  /// closes the one it replaces.
  Future<void> attach(WyrmSession session) async {
    final old = _session;
    _session = session;
    _guarded = StepUpSession(session, _stepUpGate);
    connection.attach(session.connection);
    liveValues.attach(session.api, _store.state.live.watched.keys);
    treeWatch.attach(session.api, _store.state.nodes.expanded);
    liveLists.attach(session.api, _store.state.live.lists.keys);
    agentTasks.attach(session.api);
    flowWatch.attach(session.api);
    flowPreview.attach(session.api);
    viewBridge.attach(session.api);
    draftBridge.attach(session.api);
    artifactBridge.attach(session.api);
    // the gateway's `me` stream, when it serves one (ADR 0062)
    rights.attach(
      session.api,
      () async => (await login.info(session.base))?.features.meStream ?? false,
    );
    if (handoffOf(session) case final gateway?) {
      final trust = this.trust;
      await viewerShare.attach(
        gateway.base.uri,
        trust.client,
        info: () => login.info(session.base),
      );
    }
    if (old != null && !identical(old, session)) {
      await old.close();
    }
  }

  /// Stops every service's subscriptions and closes the session in use; a
  /// browser sign-in that waits (the idle lock's, a test's) ends with it.
  Future<void> detach() async {
    final old = _session;
    _session = null;
    _guarded = null;
    idleLock.stop();
    endStepUp(confirmed: false);
    await endSso();
    await connection.detach();
    liveValues.detach();
    treeWatch.detach();
    liveLists.detach();
    agentTasks.detach();
    studioCalls.end();
    flowWatch.detach();
    flowPreview.detach();
    viewBridge.detach();
    draftBridge.detach();
    artifactBridge.detach();
    rights.detach();
    await viewerShare.detach();
    // what was kept in memory goes with the session; the record on disk
    // stays for the next log in of the same user on the same gateway
    answerCache.close();
    await old?.close();
  }

  Completer<bool>? _stepUp;
  WyrmException? _refusal;

  /// The `confirm_required` refusal the open step-up signs, or null.
  WyrmException? get stepUpRefusal => _refusal;

  /// One dialog at a time: a refusal that comes while one is open waits for
  /// it, then sends its request again (a confirm holds for 5 minutes).
  Future<bool> _stepUpGate(
    WyrmException refusal,
    List<StepUpLine> lines,
  ) async {
    final open = _stepUp;
    if (open != null) {
      return open.future;
    }
    final c = _stepUp = Completer<bool>();
    _refusal = refusal;
    _store.dispatchSync(ShowStepUpAction(_applying() ?? lines));
    try {
      return await c.future;
    } finally {
      if (identical(_stepUp, c)) {
        _stepUp = null;
        _refusal = null;
      }
    }
  }

  /// What *Review and apply* is applying, when it is: the staged changes
  /// the user may apply, each with its level (board `UnlockStepUp`).
  List<StepUpLine>? _applying() {
    final s = _store.state;
    if (!Waiting(_store.isWaiting).applyChanges) {
      return null;
    }
    final site = SelectSite(s);
    return [
      for (final id in s.changes.view)
        if (s.changes.table[id] case final c?)
          if (site.can(c.level, c.key))
            StepUpLine(
              level: c.level,
              deed: switch (c.action) {
                final a? => StepUpDeed.action(a),
                null => StepUpDeed.change(
                  op: c.op,
                  field: c.field,
                  to: c.to,
                ),
              },
              key: c.key,
            ),
    ];
  }

  /// Ends the open step-up: its request goes again when [confirmed].
  void endStepUp({required bool confirmed}) {
    final c = _stepUp;
    if (c != null && !c.isCompleted) {
      c.complete(confirmed);
    }
  }

  /// Reads that run again after the gateway socket is back (each screen adds
  /// its Retrieve action here, docs/studio.md §5.2).
  final reloads = <void Function(Store<AppState> store)>[
    (store) => store.dispatch(ReloadShownAction()),
  ];

  /// `site.connected` from the client's socket.
  late final connection = WyrmConnectionService(
    listener: WyrmConnectionDispatcher(
      store: _store,
      onReconnect: (store) {
        for (final reload in reloads) {
          reload(store);
        }
      },
    ),
  );

  /// One subscription per key on screen, batched every 200 ms.
  late final liveValues = LiveValuesService(
    listener: LiveValuesDispatcher(store: _store),
  );

  /// One live list per open tree node.
  late final treeWatch = TreeWatchService(
    listener: TreeWatchDispatcher(store: _store),
  );

  /// One live list per key a shown screen lists (`live.lists`): History's
  /// groups and watches, the flows of `dataflows`.
  late final liveLists = LiveListsService(
    listener: LiveListsDispatcher(store: _store),
  );

  /// The task states of the agent link in use.
  /// The answers kept per user and gateway (docs/design/specs/offline.md
  /// §3), in memory and in [settings].
  late final answerCache = AnswerCacheService(
    listener: AnswerCacheDispatcher(store: _store),
    records: AnswerRecords(settings),
    clock: clock,
  );

  late final agentTasks = AgentTasksService(
    listener: AgentTasksDispatcher(store: _store),
  );

  /// The live values of the flow open in the editor (ADR 0038 §3).
  late final flowWatch = FlowWatchService(
    listener: FlowWatchDispatcher(store: _store),
  );

  /// The live values of the draft being edited (`dataflows` ▸ `preview`).
  late final flowPreview = FlowPreviewService(
    listener: FlowPreviewDispatcher(store: _store),
  );

  /// *Find on this network*: the `_wyrm._tcp` browse (ADR 0050 §2.3).
  /// The hosts of the HTML pages on screen (ADR 0058).
  late final artifactBridge = ArtifactBridgeService(
    listener: ArtifactBridgeDispatcher(store: _store),
  );

  /// The site lets HTML pages set values and run actions
  /// (`gateway.artifacts.writes`, ADR 0058 decision 7), read now. False
  /// when nobody is logged in or the gateway does not answer.
  Future<bool> artifactWrites() async {
    final base = _session?.base;
    return base != null && ((await login.info(base))?.artifactWrites ?? false);
  }

  /// The values of the page of a draft on screen in the inbox: a bridge of
  /// its own, so what is proposed never writes where a view reads.
  late final draftBridge = ViewBridgeService(
    listener: DraftBridgeDispatcher(store: _store),
  );

  /// The values, lists and meta of the view on screen in the views lab
  /// (docs/design/specs/genui-views.md).
  late final viewBridge = ViewBridgeService(
    listener: ViewBridgeDispatcher(store: _store),
  );

  late final gatewayBrowser = GatewayBrowserService(
    listener: GatewayBrowserDispatcher(store: _store),
    backend: _browser,
    duration: browseDuration,
  );

  /// The session's rights as the gateway's `me` stream tells them
  /// (ADR 0062).
  late final rights = RightsService(
    listener: RightsDispatcher(store: _store),
  );

  late final traffic = TrafficService(
    listener: TrafficDispatcher(store: _store),
  );

  late final connectivity = ConnectivityService(
    listener: ConnectivityDispatcher(store: _store),
  );

  /// The return of a browser sign-in (ADR 0060): the `wyrm-studio://`
  /// link, or the loopback server on Windows and Linux.
  late final ssoReturn = SsoReturnService(
    listener: SsoReturnDispatcher(store: _store),
    channel: _ssoChannel,
  );

  /// Studio's published views in a browser (ADR 0057).
  late final viewerShare = ViewerShareService(
    listener: ViewerShareDispatcher(store: _store),
    project: servedProject,
    webRoot: switch (viewerRoot) {
      final path? => Directory(path),
      null => null,
    },
    // beside Studio's settings; a store in memory keeps none, and so does
    // a Studio with no viewer to share (a browser has no files at all)
    tlsDirectory: viewerRoot == null ? null : settingsFolder(settings),
    records: viewerRoot == null ? null : ViewerServers(settings),
    clock: clock,
  );

  /// Studio's own MCP server (ADR 0079). It listens only once a desktop's
  /// window is up and the person turned it on (`StartStudioMcpAction`).
  late final studioMcp = StudioMcpService(
    listener: StudioMcpDispatcher(store: _store),
    kept: McpClients(settings),
    // beside Studio's settings and never in them
    keys: switch (settingsFolder(settings)) {
      final folder? => FileMcpKeys(folder),
      null => MemoryMcpKeys(),
    },
    tools: studioTools(),
    clock: clock,
  );

  /// The published project [id] as the viewer server sends it to [who], or
  /// null when it does not serve it: not kept, not published, withdrawn,
  /// or not open to [who].
  Future<String?> servedProject(String id, ProjectViewer who) async {
    final entry = projectEntriesOf(
      await viewProjects.list(),
    ).where((e) => e.id == id).firstOrNull;
    final version = entry?.published;
    if (entry == null || version == null || !viewerServes(entry, who)) {
      return null;
    }
    final kept = await viewProjects.readVersion(id, version.number);
    return kept == null
        ? null
        : servedProjectText(
            contentOf(kept),
            writes: entry.writes,
            artifacts: entry.artifactsInBrowser,
          );
  }

  /// The idle lock's clock (ADR 0050 §1.4).
  late final idleLock = IdleLockService(
    listener: IdleLockDispatcher(store: _store),
  );

  /// Runs the async service initialization. Call once, right after the store
  /// is created (see `run_env.dart`).
  Future<void> warmUp() async {
    await connectivity.start();
    await connection.start();
    await liveValues.start();
    await treeWatch.start();
    await liveLists.start();
    await agentTasks.start();
    await answerCache.start();
    await flowWatch.start();
    await flowPreview.start();
    await traffic.start();
    await viewBridge.start();
    await draftBridge.start();
    await artifactBridge.start();
    await rights.start();
    await idleLock.start();
    await ssoReturn.start();
    await accessWatch.start();
    await gatewayBrowser.start();
    await viewerShare.start();
    if (await settings.get<bool>(SetReadsProjectsAction.key) case false) {
      await _store.dispatchAndWait(SetReadsProjectsAction(on: false));
    }
    if (await settings.get<int>(SetViewSharePortAction.key) case final port?) {
      await _store.dispatchAndWait(SetViewSharePortAction(port));
    }
    if (await settings.get<bool>(SetViewShareNetworkAction.key) ?? false) {
      await _store.dispatchAndWait(SetViewShareNetworkAction(on: true));
    }
    final share = await settings.get<bool>(SetViewShareAction.key) ?? false;
    if (share) {
      await _store.dispatchAndWait(SetViewShareAction(on: true));
    }
  }
}
