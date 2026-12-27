import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:logging/logging.dart';
import 'package:wyrm_client/wyrm_client.dart' show GatewayIdentity, Value;

import '../artifacts/artifact_page.dart';
import 'view_access.dart';
import 'viewer_handoff.dart';
import 'viewer_known.dart';
import 'viewer_place.dart';

final _log = Logger('studio.viewer');

/// The published project [id] as the viewer reads it (JSON text) when it
/// is served to [who]; null when it is not: no such project, not
/// published, withdrawn, or not open to [who] (`viewerServes`).
typedef ServedProject = Future<String?> Function(String id, ProjectViewer who);

/// Studio's own web server for published views (ADR 0057): the broker
/// holds no screens, Studio serves them.
///
/// - `/viewer/api/projects/<id>`: the published project, for a viewer the
///   gateway knows (`Authorization: Bearer <the viewer's own session>`,
///   checked by `/api/me` of the gateway) and the project is open to.
///   Every refusal is the same `404`, which names no reason.
/// - `/api/ws` and the few `/api/*` paths a viewer uses ([passedPaths]):
///   passed to the gateway as they come. Nothing is added: a viewer reads
///   and writes with its own session and rights, Studio never lends its
///   own. Every other path of the gateway answers `404` here: the server
///   is no second door to its administration. A server the gateway knows
///   ([known], ADR 0078) signs whose address each request has, also when a
///   browser sent such headers itself (those are dropped), and passes the
///   start and the exchange of a company sign-in.
/// - `/viewer/api/server`: the id of [known], for the page's company
///   sign-in; `404` when the browser is not on one of its names.
///
/// It is one process with Studio's windows, so what a caller can make it
/// hold is bounded: [maxRequests] at once, [maxBody] per request,
/// [maxSockets] WebSockets, [quiet] without a byte.
/// - `/viewer/...`: the files of the viewer's web build ([webRoot]); a path
///   that is no file is the viewer's page (it reads the project's id from
///   the address).
///
/// A password crosses it, so it listens on loopback, or on every address
/// of the computer only over TLS (ADR 0057 decision 4): [start] refuses a
/// plain listener off loopback. On loopback a request whose `Host` is not
/// the address it listens on is refused: a page of another site that
/// names this port must not reach the gateway through it. Over TLS a
/// browser checks the certificate against the name it asked for, which
/// such a page cannot pass.
final class ViewerServer {
  ViewerServer({
    required this.gateway,
    required this.client,
    required this.project,
    this.webRoot,
    this.known,
    this.handedTo = _nobody,
  });

  static String? _nobody(String session) => null;

  /// The gateway requests are passed to (`http(s)://host:port`).
  final Uri gateway;

  /// The client that reaches [gateway]: the one that trusts its pinned CA.
  final HttpClient client;
  final ServedProject project;

  /// The directory of the viewer's web build; null: no viewer is packed,
  /// only the project and the gateway are served.
  final Directory? webRoot;

  /// This server as the gateway knows it; null: it does not, and every
  /// request counts at this computer's address.
  final KnownViewer? known;

  /// The project Studio handed the session to (*Open in browser*), or
  /// null. That tab is the person at Studio, who may see every project
  /// Studio keeps, though its session is cut to one.
  final String? Function(String session) handedTo;

  HttpServer? _server;

  /// The gateway's paths a viewer uses: its log-in, who it is, its
  /// sign-out, the WebSocket's ticket, a large invoke, a confirmation.
  static const passedPaths = {
    '/api/info',
    '/api/login',
    '/api/me',
    '/api/me/sign-out',
    '/api/ws-ticket',
    '/api/invoke',
    '/api/confirm',
  };

  /// `POST /api/sso/<method>/start` and `POST /api/sso/exchange`: a company
  /// sign-in on the page. Only a server the gateway knows is told where to
  /// send the browser back.
  bool _signsIn(HttpRequest request) =>
      known != null &&
      request.method == 'POST' &&
      switch (request.uri.path.split('/')) {
        ['', 'api', 'sso', 'exchange'] => true,
        ['', 'api', 'sso', final id, 'start'] => _methodId.hasMatch(id),
        _ => false,
      };

  static final _methodId = RegExp(r'^[A-Za-z0-9._-]{1,64}$');

  /// The most requests served at once; one more answers `503`.
  static const maxRequests = 64;

  /// The largest body passed to the gateway; a larger one answers `413`.
  static const int maxBody = 8 * 1024 * 1024;

  /// The largest refused body (over [maxBody]) that is still read to its
  /// end, and dropped, before its `413`, so that the answer reaches the
  /// caller; past it the connection is cut.
  static const int maxDropped = 2 * maxBody;

  /// The most WebSockets passed at once.
  static const maxSockets = 32;

  /// How long a request or an idle connection may send nothing.
  static const quiet = Duration(seconds: 30);

  /// How long [stop] waits for the WebSockets to take their close.
  static const closing = Duration(seconds: 1);

  var _busy = 0;

  /// The one-time codes of *Open in browser*.
  final handoffs = ViewerHandoffs();
  var _secure = false;
  final _sockets = <WebSocket>{};
  final _passages = <_Passage>{};

  /// The port it listens on; null while it does not.
  int? get port => _server?.port;

  /// Starts listening on [port] (0: any free one): on loopback, or with
  /// [tls] on every IPv4 address of the computer.
  Future<int> start({int port = 0, SecurityContext? tls}) async {
    final server = tls == null
        ? await HttpServer.bind(InternetAddress.loopbackIPv4, port)
        : await HttpServer.bindSecure(InternetAddress.anyIPv4, port, tls);
    _secure = tls != null;
    server.idleTimeout = quiet;
    _server = server;
    server.listen(
      (request) => unawaited(_serve(request)),
      onError: (Object e) => _log.warning('viewer server: $e'),
    );
    return server.port;
  }

  /// Stops listening and closes what is open.
  Future<void> stop() async {
    final server = _server;
    _server = null;
    handoffs.clear();
    // A side that takes nothing cannot take its close either: it is not
    // waited for past [closing], its silence ends it ([quiet]).
    await Future.wait([
      for (final p in _passages.toList()) p.end(WebSocketStatus.goingAway),
    ]).timeout(closing, onTimeout: () => const []);
    _passages.clear();
    _sockets.clear();
    await server?.close(force: true);
  }

  Future<void> _serve(HttpRequest request) async {
    // No page frames the viewer, no browser guesses a type, no address
    // of it goes on as a referrer.
    request.response.headers
      ..set('x-content-type-options', 'nosniff')
      ..set('x-frame-options', 'DENY')
      // `frame-src`: an HTML page of a view (ADR 0058) runs in a frame
      // made from text; that frame goes nowhere else, and takes this
      // policy over.
      ..set('content-security-policy', viewerCsp)
      ..set('x-dns-prefetch-control', 'off')
      ..set('referrer-policy', 'no-referrer');
    if (_busy >= maxRequests) {
      return _plain(request, HttpStatus.serviceUnavailable);
    }
    _busy++;
    try {
      await _route(request);
    } finally {
      _busy--;
    }
  }

  Future<void> _route(HttpRequest request) async {
    try {
      final segments = request.uri.pathSegments;
      if (!_ownHost(request) || segments.any((s) => s == '..')) {
        return await _plain(request, HttpStatus.notFound);
      }
      switch (segments) {
        case ['api', 'ws']:
          await _socket(request);
        case ['api', ...]
            when passedPaths.contains(request.uri.path) || _signsIn(request):
          await _pass(request);
        case ['viewer', 'api', 'server']:
          await _known(request);
        case ['viewer', 'api', 'handoff']:
          await _handoff(request);
        case ['viewer', 'api', 'projects', final id]:
          await _project(request, id);
        case ['viewer', ...final rest]:
          await _file(request, rest);
        default:
          await _plain(request, HttpStatus.notFound);
      }
    } on Object catch (e) {
      // never a value of the request: it may carry a session
      _log.warning('viewer server: ${request.method} failed: ${e.runtimeType}');
      try {
        await _plain(request, HttpStatus.badGateway);
      } on Object {
        // the answer was already begun
      }
    }
  }

  /// The request names this server as its host.
  bool _ownHost(HttpRequest request) {
    final host = request.headers.host;
    return request.headers.port == _server?.port &&
        (_secure ||
            host == 'localhost' ||
            host == InternetAddress.loopbackIPv4.address);
  }

  Future<void> _plain(HttpRequest request, int status) async {
    request.response
      ..statusCode = status
      ..headers.set(HttpHeaders.cacheControlHeader, 'no-store');
    await request.response.close();
  }

  /// The address of [id] for a tab on this computer that takes over the
  /// session [held] (text of `heldSessionText`); null while it does not
  /// listen. The link is good once, for [viewerHandoffLife].
  Uri? openLink(String id, String held) {
    final at = _server?.port;
    if (at == null) {
      return null;
    }
    return Uri(
      scheme: _secure ? 'https' : 'http',
      host: InternetAddress.loopbackIPv4.address,
      port: at,
      pathSegments: ['viewer', id],
      fragment: handoffFragment(handoffs.offer(held)),
    );
  }

  /// `POST /viewer/api/handoff {code}`: the session a code stands for,
  /// once, to a caller on this computer alone. Every refusal is the same
  /// `404`.
  Future<void> _handoff(HttpRequest request) async {
    final near = request.connectionInfo?.remoteAddress.isLoopback ?? false;
    // A page of another site must not spend or try codes: a browser
    // names the page's origin on a POST.
    final origin = request.headers.value('origin');
    final own =
        origin == null ||
        origin ==
            '${_secure ? 'https' : 'http'}://'
                '${InternetAddress.loopbackIPv4.address}:${_server?.port}';
    if (request.method != 'POST' || !near || !own) {
      return _plain(request, HttpStatus.notFound);
    }
    final body = <int>[];
    await for (final part in request) {
      body.addAll(part);
      if (body.length > 256) {
        return _plain(request, HttpStatus.notFound);
      }
    }
    final text = switch (handoffAsked(body)) {
      final code? => handoffs.take(code),
      null => null,
    };
    if (text == null) {
      return _plain(request, HttpStatus.notFound);
    }
    return _json(request, text);
  }

  /// `/viewer/api/server`: the id of the gateway's record of this server,
  /// when the browser is where the gateway would send it back.
  Future<void> _known(HttpRequest request) {
    final id = switch (known) {
      final k?
          when _secure &&
              k.port == _server?.port &&
              k.names.contains(request.headers.host?.toLowerCase()) =>
        k.id,
      _ => null,
    };
    if (id == null || request.method != 'GET') {
      return _plain(request, HttpStatus.notFound);
    }
    return _json(request, viewerServerText(id));
  }

  Future<void> _json(HttpRequest request, String text) async {
    request.response
      ..statusCode = HttpStatus.ok
      ..headers.contentType = ContentType.json
      ..headers.set(HttpHeaders.cacheControlHeader, 'no-store')
      ..write(text);
    await request.response.close();
  }

  /// The headers that name the browser of [request] to the gateway, for
  /// the request [method] [target] that goes there; none without a record.
  Map<String, String> _names(
    HttpRequest request,
    String method,
    String target,
  ) => switch ((known, request.connectionInfo?.remoteAddress.address)) {
    (final k?, final address?) => k.headers(
      address: address,
      method: method,
      target: target,
    ),
    _ => const {},
  };

  /// The path and query [uri] is asked for with.
  static String _target(Uri uri) =>
      uri.hasQuery ? '${uri.path}?${uri.query}' : uri.path;

  /// `/viewer/api/projects/<id>`.
  Future<void> _project(HttpRequest request, String id) async {
    if (request.method != 'GET') {
      return _plain(request, HttpStatus.methodNotAllowed);
    }
    final me = await _viewer(request);
    final text = me == null ? null : await _served(request, id, me);
    if (text == null) {
      return _plain(request, HttpStatus.notFound);
    }
    return _json(request, text);
  }

  /// The project [id] for [me]. A session cut to a project (ADR 0078)
  /// opens that one alone. The gateway checks the project's name against
  /// nothing, so it opens by itself only what its person may open; the
  /// tab Studio handed it to is the person at Studio.
  Future<String?> _served(HttpRequest request, String id, GatewayIdentity me) {
    final cut = me.viewer;
    if (cut != null && cut.project != id) {
      return Future.value();
    }
    final handed = cut != null && handedTo(_bearer(request) ?? '') == id;
    return project(
      id,
      handed ? const ProjectViewer(admin: true) : ProjectViewer.of(me),
    );
  }

  /// The session of [request], or null.
  static String? _bearer(HttpRequest request) {
    const lead = 'Bearer ';
    final v = request.headers.value(HttpHeaders.authorizationHeader);
    return v != null && v.startsWith(lead) ? v.substring(lead.length) : null;
  }

  /// Who the gateway says the request's session is; null when it has no
  /// session or the gateway does not know it.
  Future<GatewayIdentity?> _viewer(HttpRequest request) async {
    final bearer = _bearer(request);
    if (bearer == null) {
      return null;
    }
    final ask = await client.getUrl(gateway.resolve('/api/me'));
    ask.headers.set(HttpHeaders.authorizationHeader, 'Bearer $bearer');
    _names(request, 'GET', _target(ask.uri)).forEach(ask.headers.set);
    final answer = await ask.close();
    final bytes = await answer.fold(BytesBuilder(copy: false), (b, chunk) {
      b.add(chunk);
      return b;
    });
    if (answer.statusCode != HttpStatus.ok) {
      return null;
    }
    try {
      return GatewayIdentity.fromValue(Value.fromCbor(bytes.takeBytes()));
    } on Object {
      // not an answer of a gateway
      return null;
    }
  }

  /// The headers of a request that go on to the gateway, and those of its
  /// answer that come back: no cookie, no hop-by-hop header.
  static const List<String> _onward = [
    HttpHeaders.authorizationHeader,
    HttpHeaders.contentTypeHeader,
    HttpHeaders.acceptHeader,
  ];
  static const List<String> _back = [
    HttpHeaders.contentTypeHeader,
    HttpHeaders.wwwAuthenticateHeader,
    HttpHeaders.retryAfterHeader,
  ];

  /// `/api/*`: the request as it came, to the gateway; its answer back.
  Future<void> _pass(HttpRequest request) async {
    if (request.contentLength > maxBody) {
      return _tooLarge(request, request);
    }
    final ask = await client.openUrl(request.method, _onGateway(request.uri));
    // An answer that sends the caller elsewhere is not fetched from this
    // computer in its place.
    ask.followRedirects = false;
    for (final name in _onward) {
      if (request.headers.value(name) case final v?) {
        ask.headers.set(name, v);
      }
    }
    _names(
      request,
      ask.method.toUpperCase(),
      _target(ask.uri),
    ).forEach(ask.headers.set);
    ask.contentLength = request.contentLength;
    var sent = 0;
    try {
      // A body without a length is counted as it comes: past [maxBody]
      // nothing more goes on, and the rest is read and dropped as
      // [_tooLarge] drops it; a caller that stops sending is let go.
      await ask.addStream(
        request
            .timeout(quiet)
            .transform(
              StreamTransformer<Uint8List, List<int>>.fromHandlers(
                handleData: (part, sink) {
                  sent += part.length;
                  if (sent <= maxBody) {
                    sink.add(part);
                  } else if (sent > maxDropped) {
                    sink.addError(const _TooLarge());
                  }
                },
              ),
            ),
      );
    } on Object {
      ask.abort();
      rethrow;
    }
    if (sent > maxBody) {
      ask.abort();
      return _refused(request);
    }
    final answer = await ask.close();
    final response = request.response..statusCode = answer.statusCode;
    for (final name in _back) {
      if (answer.headers.value(name) case final v?) {
        response.headers.set(name, v);
      }
    }
    response.headers.set(HttpHeaders.cacheControlHeader, 'no-store');
    response.contentLength = answer.contentLength;
    await response.addStream(answer);
    await response.close();
  }

  /// Answers `413` to a body over [maxBody]. Its bytes ([rest]) are read
  /// and dropped first, while the body is not over [maxDropped] and the
  /// caller does not go [quiet]: a socket closed with bytes unread is
  /// reset, and the reset can lose the answer on its way to the caller.
  /// Past that bound the connection is cut.
  Future<void> _tooLarge(HttpRequest request, Stream<List<int>> rest) async {
    var dropped = 0;
    await for (final part in rest.timeout(quiet)) {
      dropped += part.length;
      if (dropped > maxDropped) {
        throw const _TooLarge();
      }
    }
    return _refused(request);
  }

  /// The `413` of a body read to its end; the connection closes after it.
  Future<void> _refused(HttpRequest request) {
    request.response.persistentConnection = false;
    return _plain(request, HttpStatus.requestEntityTooLarge);
  }

  /// [uri] of a request, on the gateway: its path and query as they are.
  Uri _onGateway(Uri uri, {String? scheme}) => gateway.replace(
    scheme: scheme,
    // `Uri` knows no default port of `wss`
    port: scheme == null ? null : gateway.port,
    path: uri.path,
    query: uri.hasQuery ? uri.query : null,
  );

  /// `/api/ws`: a WebSocket to the gateway with the request's ticket, the
  /// frames passed both ways until one side closes.
  Future<void> _socket(HttpRequest request) async {
    if (!WebSocketTransformer.isUpgradeRequest(request)) {
      return _plain(request, HttpStatus.badRequest);
    }
    if (_sockets.length >= maxSockets * 2) {
      return _plain(request, HttpStatus.serviceUnavailable);
    }
    // an empty query (`/api/ws?`) is no query: `WebSocket.connect` drops it
    final asked = request.uri;
    final to = _onGateway(
      asked.query.isEmpty ? Uri(path: asked.path) : asked,
      scheme: gateway.scheme == 'https' ? 'wss' : 'ws',
    );
    final WebSocket up;
    try {
      up = await WebSocket.connect(
        to.toString(),
        headers: _names(request, 'GET', _target(to)),
        customClient: client,
      );
    } on Object {
      // the gateway refused the ticket, or is away
      return _plain(request, HttpStatus.badGateway);
    }
    final WebSocket down;
    try {
      down = await WebSocketTransformer.upgrade(request);
    } on Object {
      // the caller left: the gateway's side is not kept
      await up.close(WebSocketStatus.goingAway);
      return;
    }
    // A side that is gone without a close is found by its silence.
    up.pingInterval = quiet;
    down.pingInterval = quiet;
    _sockets
      ..add(up)
      ..add(down);
    _join(up, down);
    _join(down, up);
  }

  /// What [from] sends goes to [to]; when [from] closes, [to] is closed
  /// with its code where a peer may send that code.
  void _join(WebSocket from, WebSocket to) {
    late final _Passage passage;
    passage = _Passage(
      from,
      to,
      onDone: () {
        _sockets
          ..remove(from)
          ..remove(to);
        _passages.remove(passage);
        final code = from.closeCode;
        unawaited(
          passage.end(_sendable(code) ? code : WebSocketStatus.goingAway),
        );
      },
    );
    _passages.add(passage);
  }

  /// A close code one side may send: normal closure, or one of the
  /// application's (the gateway's `4001`, session ended).
  static bool _sendable(int? code) =>
      code != null &&
      (code == WebSocketStatus.normalClosure || (code >= 3000 && code < 5000));

  /// `/viewer/...`: a file of the web build, or the viewer's page.
  Future<void> _file(HttpRequest request, List<String> rest) async {
    final root = webRoot;
    if (root == null || (request.method != 'GET' && request.method != 'HEAD')) {
      return _plain(request, HttpStatus.notFound);
    }
    final file = _inBuild(root, rest) ?? _inBuild(root, const ['index.html']);
    if (file == null) {
      return _plain(request, HttpStatus.notFound);
    }
    final response = request.response
      ..statusCode = HttpStatus.ok
      ..headers.contentType = _typeOf(file.path)
      ..headers.set(HttpHeaders.cacheControlHeader, 'no-cache')
      ..contentLength = file.lengthSync();
    if (request.method == 'GET') {
      await response.addStream(file.openRead());
    }
    await response.close();
  }

  /// The file [names] name below [root], when it is a file of the build:
  /// every name is a plain one (a decoded segment may carry a separator:
  /// `%2F`), and the file it leads to, with every link followed, is still
  /// inside the build.
  static File? _inBuild(Directory root, List<String> names) {
    final plain =
        names.isNotEmpty &&
        names.every(
          (n) =>
              n.isNotEmpty &&
              !n.startsWith('.') &&
              !n.contains('/') &&
              !n.contains(r'\'),
        );
    if (!plain) {
      return null;
    }
    final file = File([root.path, ...names].join(Platform.pathSeparator));
    if (!file.existsSync()) {
      return null;
    }
    final inside =
        '${root.resolveSymbolicLinksSync()}${Platform.pathSeparator}';
    return file.resolveSymbolicLinksSync().startsWith(inside) ? file : null;
  }

  static ContentType _typeOf(String path) {
    final ending = path.substring(path.lastIndexOf('.') + 1);
    return _FileKind.values
            .where((k) => k.endings.contains(ending))
            .firstOrNull
            ?.type ??
        ContentType.binary;
  }
}

/// One direction of a passed WebSocket. A frame is read from one side only
/// when the other side takes it: a viewer that reads slowly slows the
/// gateway's stream down (which drops what is late by its own rules), it
/// does not fill Studio's memory.
final class _Passage {
  _Passage(WebSocket from, this._to, {required void Function() onDone}) {
    _reading = from.listen(
      (frame) {
        if (!_frames.isClosed) {
          _frames.add(frame);
        }
      },
      onError: (Object _) {},
      onDone: onDone,
      cancelOnError: true,
    );
    _frames
      ..onPause = _reading.pause
      ..onResume = _reading.resume;
    _sent = _to.addStream(_frames.stream);
  }

  final WebSocket _to;
  final _frames = StreamController<Object?>(sync: true);
  late final StreamSubscription<Object?> _reading;
  late final Future<void> _sent;

  /// Passes nothing more and closes the receiving side with [code], after
  /// the frames it was already given: a WebSocket cannot be closed while a
  /// stream is added to it.
  Future<void> end(int? code) async {
    unawaited(_frames.close());
    // reads on, so that the other side's close is seen
    _reading.resume();
    try {
      await _sent;
      await _to.close(code);
    } on Object {
      // it is gone already
    }
  }
}

/// A body larger than `ViewerServer.maxDropped`: the connection is cut.
final class _TooLarge implements Exception {
  const _TooLarge();
}

/// The kinds of file a web build has, by the ending of their names.
enum _FileKind {
  html(['html']),
  script(['js', 'mjs']),
  wasm(['wasm']),
  json(['json']),
  css(['css']),
  png(['png']),
  svg(['svg']),
  font(['ttf', 'otf']);

  const _FileKind(this.endings);

  final List<String> endings;

  ContentType get type => switch (this) {
    html => ContentType.html,
    script => ContentType('text', 'javascript', charset: 'utf-8'),
    wasm => ContentType('application', 'wasm'),
    json => ContentType.json,
    css => ContentType('text', 'css', charset: 'utf-8'),
    png => ContentType('image', 'png'),
    svg => ContentType('image', 'svg+xml'),
    font => ContentType('font', 'ttf'),
  };
}

/// The JSON text of [value], for a [ServedProject].
String servedJson(Object? value) => jsonEncode(value);
