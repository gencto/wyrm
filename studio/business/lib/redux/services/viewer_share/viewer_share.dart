import 'dart:async';
import 'dart:io';

import 'package:logging/logging.dart';
import 'package:models/view_share.dart';
import 'package:models/view_share_fault.dart';
import 'package:wyrm_client/wyrm_client.dart' show GatewaySession;

import '../../../common/services/interface.dart';
import '../../../wyrm/views/viewer_handoff.dart';
import '../../../wyrm/views/viewer_handoff_page.dart';
import '../../../wyrm/views/viewer_server.dart';
import '../../../wyrm/views/viewer_tls.dart';

final _log = Logger('studio.viewer');

/// What the sharing service tells whoever listens: the port it listens on
/// now (null: it does not) and why not, when it should.
abstract class ViewerShareServiceListener {
  /// [host] and [fingerprint] are there while it listens for other
  /// computers (over TLS).
  void onShare({
    int? port,
    ViewShareFault? fault,
    String? host,
    String? fingerprint,
  });
}

/// Studio's sharing of published views in a browser (ADR 0057): it runs
/// [ViewerServer] while *Share views* is on and somebody is logged in on a
/// gateway, in front of that gateway, and stops it otherwise.
class ViewerShareService extends DisposableServiceInterface {
  ViewerShareService({
    required this._listener,
    required this._project,
    this._webRoot,
    this._port = ViewShare.defaultPort,
    this._tlsDirectory,
    this._clock = DateTime.now,
    this._pageParent,
  });

  final ViewerShareServiceListener _listener;
  final ServedProject _project;

  /// The directory of the viewer's web build; null: none is packed.
  final Directory? _webRoot;

  /// The port the server is to listen on; 0: any free one.
  int _port;

  /// Where Studio keeps its own certificate; null: one per run.
  final String? _tlsDirectory;
  final DateTime Function() _clock;

  /// Where the pages of *Open in browser* are made; null: the system's
  /// temporary directory.
  final Directory? _pageParent;

  var _on = false;
  var _network = false;
  final _pages = <File>{};

  /// The fingerprint of the certificate it serves with; null on loopback.
  String? _served;
  Timer? _renew;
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

  /// The *Open to the network* setting: other computers, over HTTPS.
  Future<void> setNetwork({required bool on}) {
    _network = on;
    return _apply(restart: true);
  }

  /// The port to listen on from now on; the server moves there at once.
  Future<void> setPort(int port) {
    if (port == _port) {
      return Future.value();
    }
    _port = port;
    return _apply(restart: true);
  }

  /// Studio locked: a link of *Open in browser* that nobody used yet
  /// opens nothing any more, for it carries the session of the person who
  /// left. The views stay shared: each viewer has a log-in of their own.
  void dropLinks() {
    _server?.handoffs.clear();
    _dropPages();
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
    if (_server != null) {
      // as it was told when it started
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
      if (!_network) {
        final at = await server.start(port: _port);
        _server = server;
        _open = open;
        _listener.onShare(port: at);
        return;
      }
      final own = await _lanAddresses();
      final host = own.isEmpty ? Platform.localHostname : own.first;
      final certificate = _certificate(own);
      final at = await server.start(port: _port, tls: certificate.context());
      _server = server;
      _open = open;
      _served = certificate.fingerprint;
      _renew ??= Timer.periodic(renewCheck, (_) => unawaited(renewIfDue()));
      _listener.onShare(
        port: at,
        host: host,
        fingerprint: certificate.fingerprint,
      );
    } on SocketException catch (e) {
      open.close(force: true);
      _log.warning('share views: port $_port: ${e.osError?.message}');
      // "Not permitted" and "access denied" (the system does not let
      // Studio listen) are not a busy port.
      final refused = const {1, 13, 10013}.contains(e.osError?.errorCode);
      _listener.onShare(
        fault: refused ? ViewShareFault.failed : ViewShareFault.portBusy,
      );
    } on Object catch (e) {
      open.close(force: true);
      _log.warning('share views: ${e.runtimeType}');
      _listener.onShare(fault: ViewShareFault.failed);
    }
  }

  /// The address of the project [id] for a tab on this computer that
  /// takes over the session [held]; null while the views are not served.
  Uri? openLink(String id, GatewaySession held) =>
      _server?.openLink(id, heldSessionText(held));

  /// What the system browser is to open for [openLink]: a file only its
  /// owner reads that leads to the link, so the one-time code is in no
  /// argument of a process. The file goes when the code is too old. Null
  /// while the views are not served.
  Uri? openPage(String id, GatewaySession held) {
    final link = openLink(id, held);
    if (link == null) {
      return null;
    }
    final page = writeHandoffPage(link, parent: _pageParent);
    _pages.add(page);
    Timer(viewerHandoffLife, () {
      _pages.remove(page);
      dropHandoffPage(page);
    });
    return page.uri;
  }

  /// The certificate for this computer's names and [own] addresses.
  ViewerCertificate _certificate(List<String> own) => keptViewerCertificate(
    _tlsDirectory,
    _names,
    addresses: _addresses(own),
    now: _clock().toUtc(),
  );

  static List<String> get _names => [Platform.localHostname, 'localhost'];

  /// Loopback first: it is always named, however many [own] there are.
  static List<String> _addresses(List<String> own) => [
    InternetAddress.loopbackIPv4.address,
    ...own,
  ];

  /// The addresses other computers reach this one at: its IPv4 addresses
  /// that are not loopback.
  static Future<List<String>> _lanAddresses() async {
    final all = await NetworkInterface.list(type: InternetAddressType.IPv4);
    return [
      for (final i in all)
        for (final a in i.addresses)
          if (!a.isLoopback && !a.isLinkLocal) a.address,
    ];
  }

  /// While it serves other computers: a certificate that came close to
  /// its end, or a computer that got another address, starts the server
  /// again with a certificate made for it. Called every [renewCheck].
  Future<void> renewIfDue() async {
    if (_server == null || _served == null) {
      return;
    }
    final own = await _lanAddresses();
    // Only asked here; the new pair is made in the service's own turn,
    // when the server starts again.
    final due = switch (_tlsDirectory) {
      final directory? => viewerCertificateDue(
        directory,
        _names,
        addresses: _addresses(own),
        now: _clock().toUtc(),
      ),
      null => false,
    };
    if (due) {
      await _apply(restart: true);
    }
  }

  /// How often [renewIfDue] runs.
  static const renewCheck = Duration(hours: 1);

  void _dropPages() => _pages
    ..forEach(dropHandoffPage)
    ..clear();

  Future<void> _stop() async {
    final server = _server;
    _server = null;
    _served = null;
    _dropPages();
    await server?.stop();
    _open?.close(force: true);
    _open = null;
  }

  @override
  Future<void> dispose() async {
    await super.dispose();
    _renew?.cancel();
    _renew = null;
    _on = false;
    await _apply();
  }
}
