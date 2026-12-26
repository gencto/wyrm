import 'dart:convert';
import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:logging/logging.dart';

import 'private_file.dart';

// Cloudflare Access in front of a gateway's public name (ADR 0080): a
// program passes it with a service token, two headers on every request.
// The token opens that door only; the login at the gateway comes after.

/// A service token of Cloudflare Access. Its [toString] leaves the secret
/// out.
final class AccessToken {
  const AccessToken._(this.id, this.secret);

  static const idHeader = 'CF-Access-Client-Id';
  static const secretHeader = 'CF-Access-Client-Secret';

  /// Longest ID or secret taken; Cloudflare's are under 80 characters.
  static const _max = 256;
  static final _graphic = RegExp(r'^[\x21-\x7e]+$');

  final String id;
  final String secret;

  /// The token of [id] and [secret] as they were typed, or copied from the
  /// dashboard as whole header lines; null when one is no header value.
  static AccessToken? of(String id, String secret) =>
      switch ((_part(idHeader, id), _part(secretHeader, secret))) {
        (final i?, final s?) => AccessToken._(i, s),
        _ => null,
      };

  static String? _part(String header, String typed) {
    var text = typed.trim();
    final colon = text.indexOf(':');
    if (colon > 0 &&
        text.substring(0, colon).trim().toLowerCase() == header.toLowerCase()) {
      text = text.substring(colon + 1).trim();
    }
    return text.length <= _max && _graphic.hasMatch(text) ? text : null;
  }

  @override
  String toString() => 'AccessToken($id)';
}

/// The service tokens of this computer, each under its gateway's origin
/// (`https://host:port`). They are never in the settings or in the state.
abstract interface class AccessTokens {
  AccessToken? read(String origin);
  void write(String origin, AccessToken token);
  void delete(String origin);
}

/// Tokens for this run alone.
final class MemoryAccessTokens implements AccessTokens {
  MemoryAccessTokens([Map<String, AccessToken> tokens = const {}])
    : _all = {...tokens};

  final Map<String, AccessToken> _all;

  @override
  AccessToken? read(String origin) => _all[origin];

  @override
  void write(String origin, AccessToken token) => _all[origin] = token;

  @override
  void delete(String origin) => _all.remove(origin);
}

/// Tokens as files only their owner reads, in a folder of their own. A
/// file others may read is no token.
final class FileAccessTokens implements AccessTokens {
  FileAccessTokens(String directory)
    : _folder = Directory('$directory/$folder');

  /// The folder inside the directory Studio is given.
  static const folder = 'access-tokens';

  final Directory _folder;

  /// What was read or written in this run; null: there is none.
  final _known = <String, AccessToken?>{};

  /// The name does not say the gateway.
  File _file(String origin) =>
      File('${_folder.path}/${sha256.convert(utf8.encode(origin))}.token');

  @override
  AccessToken? read(String origin) =>
      _known.putIfAbsent(origin, () => _load(_file(origin)));

  static AccessToken? _load(File file) {
    try {
      if (!ownerOnly(file)) {
        return null;
      }
      return switch (const LineSplitter().convert(file.readAsStringSync())) {
        [final id, final secret] => AccessToken.of(id, secret),
        _ => null,
      };
    } on FileSystemException {
      return null;
    }
  }

  /// Keeps [token]; where the disk does not take it as a private file, for
  /// this run alone.
  @override
  void write(String origin, AccessToken token) {
    _known[origin] = token;
    try {
      privateFolder(_folder);
      writePrivate(_file(origin), '${token.id}\n${token.secret}\n');
    } on FileSystemException catch (e) {
      _log.warning('the Access token is kept for this run only: ${e.message}');
    }
  }

  @override
  void delete(String origin) {
    _known[origin] = null;
    final file = _file(origin);
    if (file.existsSync()) {
      file.deleteSync();
    }
  }

  static final _log = Logger('wyrm.access');
}

/// A client that shows the token of a request's origin to Cloudflare
/// Access: over `https` to that origin only, and never on to where an
/// answer redirects.
final class AccessClient implements HttpClient {
  AccessClient(this._http, this._tokens);

  final HttpClient _http;
  final AccessTokens _tokens;

  @override
  Future<HttpClientRequest> openUrl(String method, Uri url) async {
    final request = await _http.openUrl(method, url);
    final token = url.isScheme('https') ? _tokens.read(url.origin) : null;
    if (token != null) {
      request
        ..followRedirects = false
        ..headers.set(AccessToken.idHeader, token.id)
        ..headers.set(AccessToken.secretHeader, token.secret);
    }
    return request;
  }

  @override
  Future<HttpClientRequest> getUrl(Uri url) => openUrl('GET', url);

  @override
  Future<HttpClientRequest> postUrl(Uri url) => openUrl('POST', url);

  @override
  Future<HttpClientRequest> putUrl(Uri url) => openUrl('PUT', url);

  @override
  Future<HttpClientRequest> deleteUrl(Uri url) => openUrl('DELETE', url);

  @override
  Future<HttpClientRequest> patchUrl(Uri url) => openUrl('PATCH', url);

  @override
  Future<HttpClientRequest> headUrl(Uri url) => openUrl('HEAD', url);

  // By host and port a request is plain `http`: no token goes there.

  @override
  Future<HttpClientRequest> open(
    String method,
    String host,
    int port,
    String path,
  ) => _http.open(method, host, port, path);

  @override
  Future<HttpClientRequest> get(String host, int port, String path) =>
      _http.get(host, port, path);

  @override
  Future<HttpClientRequest> post(String host, int port, String path) =>
      _http.post(host, port, path);

  @override
  Future<HttpClientRequest> put(String host, int port, String path) =>
      _http.put(host, port, path);

  @override
  Future<HttpClientRequest> delete(String host, int port, String path) =>
      _http.delete(host, port, path);

  @override
  Future<HttpClientRequest> patch(String host, int port, String path) =>
      _http.patch(host, port, path);

  @override
  Future<HttpClientRequest> head(String host, int port, String path) =>
      _http.head(host, port, path);

  @override
  Duration get idleTimeout => _http.idleTimeout;

  @override
  set idleTimeout(Duration v) => _http.idleTimeout = v;

  @override
  Duration? get connectionTimeout => _http.connectionTimeout;

  @override
  set connectionTimeout(Duration? v) => _http.connectionTimeout = v;

  @override
  int? get maxConnectionsPerHost => _http.maxConnectionsPerHost;

  @override
  set maxConnectionsPerHost(int? v) => _http.maxConnectionsPerHost = v;

  @override
  bool get autoUncompress => _http.autoUncompress;

  @override
  set autoUncompress(bool v) => _http.autoUncompress = v;

  @override
  String? get userAgent => _http.userAgent;

  @override
  set userAgent(String? v) => _http.userAgent = v;

  @override
  set authenticate(
    Future<bool> Function(Uri url, String scheme, String? realm)? f,
  ) => _http.authenticate = f;

  @override
  void addCredentials(
    Uri url,
    String realm,
    HttpClientCredentials credentials,
  ) => _http.addCredentials(url, realm, credentials);

  @override
  set connectionFactory(
    Future<ConnectionTask<Socket>> Function(
      Uri url,
      String? proxyHost,
      int? proxyPort,
    )?
    f,
  ) => _http.connectionFactory = f;

  @override
  set findProxy(String Function(Uri url)? f) => _http.findProxy = f;

  @override
  set authenticateProxy(
    Future<bool> Function(String host, int port, String scheme, String? realm)?
    f,
  ) => _http.authenticateProxy = f;

  @override
  void addProxyCredentials(
    String host,
    int port,
    String realm,
    HttpClientCredentials credentials,
  ) => _http.addProxyCredentials(host, port, realm, credentials);

  @override
  set badCertificateCallback(
    bool Function(X509Certificate cert, String host, int port)? callback,
  ) => _http.badCertificateCallback = callback;

  @override
  set keyLog(void Function(String line)? callback) => _http.keyLog = callback;

  @override
  void close({bool force = false}) => _http.close(force: force);
}

/// Whether an answer with [status] and [headers] is Cloudflare Access's and
/// not the gateway's: a redirect to its log-in page, or a refusal without
/// the CBOR every refusal of a gateway has.
bool accessAnswered(int status, HttpHeaders headers) => switch (status) {
  >= 300 && < 400 =>
    headers.value(HttpHeaders.locationHeader)?.contains('/cdn-cgi/access/') ??
        false,
  HttpStatus.unauthorized || HttpStatus.forbidden =>
    headers.value('cf-ray') != null &&
        headers.contentType?.mimeType != 'application/cbor',
  _ => false,
};
