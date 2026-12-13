import 'dart:async';
import 'dart:io';

import 'package:logging/logging.dart';
import 'package:models/view_share_fault.dart';

import '../../../common/services/interface.dart';
import '../../../wyrm/views/viewer_server.dart';

final _log = Logger('studio.viewer');

/// What the sharing service tells whoever listens: the port it listens on
/// now (null: it does not) and why not, when it should.
abstract class ViewerShareServiceListener {
  void onShare({int? port, ViewShareFault? fault});
}

/// Studio's sharing of published views in a browser (ADR 0057): it runs
/// [ViewerServer] while *Share views* is on and somebody is logged in on a
/// gateway, in front of that gateway, and stops it otherwise.
class ViewerShareService extends DisposableServiceInterface {
  ViewerShareService({
    required this._listener,
    required this._project,
    this._webRoot,
    this.port = defaultPort,
  });

  /// The port the server listens on unless told another.
  static const defaultPort = 8480;

  final ViewerShareServiceListener _listener;
  final ServedProject _project;

  /// The directory of the viewer's web build; null: none is packed.
  final Directory? _webRoot;
  final int port;

  var _on = false;
  Uri? _gateway;
  HttpClient Function()? _client;
  ViewerServer? _server;
  HttpClient? _open;
  Future<void> _turn = Future.value();

  /// The *Share views* setting.
  Future<void> setOn({required bool on}) {
    _on = on;
    return _apply();
  }

  /// Somebody is logged in on [gateway]; [client] makes the client that
  /// reaches it (the one that trusts its pinned CA).
  Future<void> attach(Uri gateway, HttpClient Function() client) {
    _gateway = gateway;
    _client = client;
    return _apply(restart: true);
  }

  /// Nobody is logged in.
  Future<void> detach() {
    _gateway = null;
    _client = null;
    return _apply();
  }

  /// One change at a time: a start never crosses a stop.
  Future<void> _apply({bool restart = false}) =>
      _turn = _turn.then((_) => _settle(restart: restart));

  Future<void> _settle({required bool restart}) async {
    final gateway = _gateway;
    final client = _client;
    final wanted = _on && gateway != null && client != null;
    if (_server != null && (!wanted || restart)) {
      await _stop();
    }
    if (!wanted) {
      _listener.onShare();
      return;
    }
    if (_server case final running?) {
      _listener.onShare(port: running.port);
      return;
    }
    final root = _webRoot;
    if (root == null || !File('${root.path}/index.html').existsSync()) {
      _listener.onShare(fault: ViewShareFault.noViewer);
      return;
    }
    final open = client();
    final server = ViewerServer(
      gateway: gateway,
      client: open,
      project: _project,
      webRoot: root,
    );
    try {
      final at = await server.start(port: port);
      _server = server;
      _open = open;
      _listener.onShare(port: at);
    } on SocketException catch (e) {
      open.close(force: true);
      _log.warning('share views: port $port: ${e.osError?.message}');
      _listener.onShare(fault: ViewShareFault.portBusy);
    } on Object catch (e) {
      open.close(force: true);
      _log.warning('share views: ${e.runtimeType}');
      _listener.onShare(fault: ViewShareFault.failed);
    }
  }

  Future<void> _stop() async {
    final server = _server;
    _server = null;
    await server?.stop();
    _open?.close(force: true);
    _open = null;
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    _on = false;
    await _apply();
  }
}
