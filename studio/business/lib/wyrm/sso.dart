import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data';

import 'package:app_links/app_links.dart';
import 'package:crypto/crypto.dart';
import 'package:logging/logging.dart';
import 'package:models/host_platform.dart';
import 'package:url_launcher/url_launcher.dart';

import 'device_keys.dart';
import 'session.dart';

/// The id of the gateway's own accounts among the sign-in methods
/// (`POST /api/login {method}`, ADR 0060).
const localMethod = 'local';

/// The custom scheme address a finished sign-in returns to on macOS, iOS
/// and Android (RFC 8252 §7.1).
final Uri ssoSchemeReturn = Uri.parse('wyrm-studio://sso');

/// The verifier and the challenge of one company sign-in (PKCE S256,
/// RFC 7636): the gateway keeps the challenge, and gives the session only
/// to who shows the verifier. The verifier never goes into the state or
/// the log.
final class SsoPkce {
  SsoPkce._(this.verifier, this.challenge);

  /// 32 bytes of [random] (the system's secure source by default) as the
  /// verifier, 43 characters of base64url.
  factory SsoPkce.random([Random? random]) {
    final r = random ?? Random.secure();
    final bytes = Uint8List.fromList([
      for (var i = 0; i < 32; i++) r.nextInt(256),
    ]);
    return SsoPkce.of(_b64(bytes));
  }

  /// The pair of a given [verifier].
  factory SsoPkce.of(String verifier) => SsoPkce._(
    verifier,
    _b64(sha256.convert(ascii.encode(verifier)).bytes),
  );

  final String verifier;
  final String challenge;

  static String _b64(List<int> bytes) =>
      base64Url.encode(bytes).replaceAll('=', '');
}

/// One browser sign-in in flight: its PKCE pair and the gateway it runs
/// on (null for a test sign-in, which runs on the session's own). A new
/// start or a Cancel replaces it, and a step that finds another one in its
/// place drops its own answer.
final class SsoFlight {
  SsoFlight(this.pkce, this.gateway);

  final SsoPkce pkce;
  final GatewayAddress? gateway;
}

/// What the browser brought back: the attempt and its one-time code.
final class SsoReturned {
  const SsoReturned({required this.attempt, required this.code});

  final String attempt;
  final String code;

  /// The return in [uri] (`…/sso?attempt=…&code=…`), or null when it is
  /// not one: another path, or a part missing.
  static SsoReturned? of(Uri uri) {
    final here = uri.scheme == ssoSchemeReturn.scheme
        ? uri.host == ssoSchemeReturn.host
        : uri.path == '/sso';
    final attempt = uri.queryParameters['attempt'] ?? '';
    final code = uri.queryParameters['code'] ?? '';
    return here && attempt.isNotEmpty && code.isNotEmpty
        ? SsoReturned(attempt: attempt, code: code)
        : null;
  }
}

/// Opens the system browser at a URL. Tests pass a fake.
abstract interface class BrowserOpener {
  /// Whether the browser took [url].
  Future<bool> open(Uri url);
}

/// The system browser, through `url_launcher`.
final class SystemBrowser implements BrowserOpener {
  const SystemBrowser();

  @override
  Future<bool> open(Uri url) async {
    try {
      return await launchUrl(url, mode: LaunchMode.externalApplication);
    } on Object catch (e) {
      // the URL holds the attempt's state: the type only
      Logger('wyrm.sso').warning('browser: ${e.runtimeType}');
      return false;
    }
  }
}

/// How a finished company sign-in comes back to Studio (ADR 0060,
/// RFC 8252). Tests pass a fake.
abstract interface class SsoReturnChannel {
  /// Starts listening and gives the return address to name at
  /// `POST /api/sso/<id>/start`. [onReturn] gets each return that arrives
  /// until [close]. An earlier listen is closed first.
  Future<Uri> open(void Function(SsoReturned returned) onReturn);

  /// Stops listening. Safe to call when nothing is open.
  Future<void> close();
}

/// Whether a browser sign-in can come back to this Studio. Not to one that
/// runs in a browser: the gateway sends a return only to the
/// `wyrm-studio://` link, to loopback or to a viewer server it knows.
bool get ssoComesBack => !onWeb;

/// The channel of this platform: the loopback server on Windows and Linux,
/// the `wyrm-studio://` link elsewhere; in a browser one that refuses.
SsoReturnChannel platformSsoReturn() => switch (hostPlatform()) {
  HostPlatform.web => const NoSsoReturn(),
  HostPlatform.windows || HostPlatform.linux => LoopbackSsoReturn(),
  HostPlatform.macos ||
  HostPlatform.ios ||
  HostPlatform.android => DeepLinkSsoReturn(),
};

/// The channel where nothing can come back ([ssoComesBack]).
final class NoSsoReturn implements SsoReturnChannel {
  const NoSsoReturn();

  @override
  Future<Uri> open(void Function(SsoReturned returned) onReturn) async =>
      throw UnsupportedError('a browser sign-in cannot return to this page');

  @override
  Future<void> close() async {}
}

/// `wyrm-studio://sso` through the OS's link handling (`app_links`):
/// macOS, iOS, Android.
final class DeepLinkSsoReturn implements SsoReturnChannel {
  StreamSubscription<Uri>? _sub;

  @override
  Future<Uri> open(void Function(SsoReturned returned) onReturn) async {
    await close();
    // Cancelled by [close].
    // ignore: cancel_subscriptions
    final sub = AppLinks().uriLinkStream.listen((uri) {
      if (SsoReturned.of(uri) case final r?) {
        onReturn(r);
      }
    });
    _sub = sub;
    return ssoSchemeReturn;
  }

  @override
  Future<void> close() async {
    final sub = _sub;
    _sub = null;
    await sub?.cancel();
  }
}

/// `http://127.0.0.1:<port>/sso` on a port the OS picks: it takes one
/// request that is a return, answers a small page, and closes. Windows and
/// Linux, where a custom scheme needs an installer.
final class LoopbackSsoReturn implements SsoReturnChannel {
  HttpServer? _server;

  /// The page the browser shows after the return, in the look of the
  /// gateway's own pages (`crates/wyrm-gateway/src/pages.css`).
  static const page =
      '<!doctype html><html lang="en"><meta charset="utf-8"> '
      '<meta name="viewport" content="width=device-width"> '
      '<title>Signed in · WYRM Studio</title><style> '
      ':root{color-scheme:dark light;--g:#0E1113;--c:#161A1D;--l:#2F373D; '
      '--t:#ECE9E1;--s:#C5CBCE;--e:#E8893A} '
      '@media(prefers-color-scheme:light){:root{--g:#F3F1EC;--c:#FFFFFF; '
      '--l:#D3CEC4;--t:#1B1F22;--s:#353B40;--e:#B0581A}} '
      '*{box-sizing:border-box}body{margin:0;min-height:100vh;padding:24px; '
      'display:grid;place-items:center;background:var(--g);color:var(--t); '
      "font:15px/1.5 'IBM Plex Sans',system-ui,sans-serif} "
      'main{width:100%;max-width:440px;padding:28px;border-radius:14px; '
      'border:1px solid var(--l);background:var(--c)} '
      'svg{width:46px;color:var(--e)}h1{margin:14px 0 8px;font-size:23px} '
      'p{margin:0;color:var(--s)}</style><main> '
      '<svg viewBox="0 0 44 24" fill="none" stroke="currentColor" '
      'stroke-width="2.6" aria-hidden="true"><circle cx="4" cy="17" r="3"/> '
      '<circle cx="13" cy="9" r="3.5"/> '
      '<circle cx="23" cy="6" r="4" fill="currentColor"/> '
      '<circle cx="33" cy="11" r="3.5"/><circle cx="40" cy="20" r="2.7"/> '
      '</svg><h1>You are signed in</h1> '
      '<p>You can close this tab and go back to WYRM Studio.</p></main>';

  @override
  Future<Uri> open(void Function(SsoReturned returned) onReturn) async {
    await close();
    final server = _server = await HttpServer.bind(
      InternetAddress.loopbackIPv4,
      0,
    );
    server.listen((req) async {
      final returned = req.method == 'GET' ? SsoReturned.of(req.uri) : null;
      final res = req.response;
      if (returned == null) {
        res.statusCode = HttpStatus.notFound;
      } else {
        res.headers
          ..contentType = ContentType.html
          ..set(HttpHeaders.cacheControlHeader, 'no-store');
        res.write(page);
      }
      try {
        await res.close();
      } on Object {
        // The browser went away: the return, if any, still counts.
      }
      if (returned != null) {
        // One return, then closed.
        if (identical(_server, server)) {
          _server = null;
        }
        await server.close(force: true);
        onReturn(returned);
      }
    });
    return Uri.parse('http://127.0.0.1:${server.port}/sso');
  }

  @override
  Future<void> close() async {
    final server = _server;
    _server = null;
    await server?.close(force: true);
  }
}
