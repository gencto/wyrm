// What the live tests of company sign-in share (sign_in_live_test.dart,
// sign_in_admin_live_test.dart): waiting, screens, the test's own calls
// to a gateway of a private CA, and a Keycloak login done by the test.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wyrm_client/wyrm_client.dart';

/// Pumps for [ms] milliseconds in steps of 100.
Future<void> settle(WidgetTester tester, [int ms = 1500]) async {
  for (var i = 0; i < ms ~/ 100; i++) {
    await tester.pump(const Duration(milliseconds: 100));
  }
}

/// Writes the app's first repaint boundary as `<temp>/wyrm-screens/<name>.png`.
Future<void> shot(WidgetTester tester, String name) async {
  await tester.pump(const Duration(milliseconds: 400));
  final boundary = tester
      .renderObjectList<RenderRepaintBoundary>(find.byType(RepaintBoundary))
      .first;
  final image = await boundary.toImage();
  final png = await image.toByteData(format: ui.ImageByteFormat.png);
  final dir = Directory('${Directory.systemTemp.path}/wyrm-screens')
    ..createSync(recursive: true);
  debugPrint('screen ${dir.path}/$name.png');
  File('${dir.path}/$name.png').writeAsBytesSync(png!.buffer.asUint8List());
}

/// Pumps until [what] is shown; fails with a screen after [seconds].
Future<void> until(WidgetTester tester, Finder what, {int seconds = 20}) async {
  for (var i = 0; i < seconds * 5; i++) {
    if (what.evaluate().isNotEmpty) {
      return;
    }
    await tester.pump(const Duration(milliseconds: 200));
  }
  await shot(tester, 'fail_${DateTime.now().millisecondsSinceEpoch}');
  fail('not shown in $seconds s: $what');
}

/// The gateway's site CA is a private one: the test's own calls (as the
/// admin, to Keycloak, to the callback) skip the check; the app pins it.
HttpClient loose() =>
    HttpClient()..badCertificateCallback = (cert, host, port) => true;

/// The gateway's local administrator, for the test's own calls.
Future<WyrmGateway> adminOf(String gateway, String password) =>
    WyrmGateway.login(
      Uri.parse(gateway),
      user: 'admin',
      password: password,
      method: 'local',
      http: loose(),
    );

/// Signs [user] in on Keycloak's login form at [url] and follows the
/// redirects to the gateway's callback; returns where the gateway sends
/// the browser back to (the app's `wyrm-studio://sso?…`).
Future<Uri> idpSignIn(String url, String user, String password) async {
  final http = loose();
  final cookies = <String, String>{};
  Future<HttpClientResponse> go(
    String method,
    Uri to, [
    Map<String, String>? form,
  ]) async {
    final rq = await http.openUrl(method, to)
      ..followRedirects = false;
    if (cookies.isNotEmpty) {
      rq.headers.set(
        'cookie',
        cookies.entries.map((e) => '${e.key}=${e.value}').join('; '),
      );
    }
    if (form != null) {
      rq.headers.contentType = ContentType(
        'application',
        'x-www-form-urlencoded',
      );
      rq.write(Uri(queryParameters: form).query);
    }
    final rs = await rq.close();
    for (final c in rs.cookies) {
      cookies[c.name] = c.value;
    }
    return rs;
  }

  var rs = await go('GET', Uri.parse(url));
  final page = await rs.transform(utf8.decoder).join();
  final action = RegExp(
    'id="kc-form-login"[^>]*action="([^"]+)"',
  ).firstMatch(page)?.group(1);
  expect(action, isNotNull, reason: 'the IdP shows its login form');
  rs = await go(
    'POST',
    Uri.parse(action!.replaceAll('&amp;', '&')),
    {'username': user, 'password': password, 'credentialId': ''},
  );
  await rs.drain<void>();
  var next = rs.headers.value('location');
  expect(next, isNotNull, reason: 'the IdP accepted $user');
  // Keycloak → the gateway's callback → the app's return address.
  for (var i = 0; i < 4 && !next!.startsWith('wyrm-studio:'); i++) {
    rs = await go('GET', Uri.parse(next));
    await rs.drain<void>();
    next = rs.headers.value('location');
    expect(next, isNotNull, reason: 'a redirect from $next');
  }
  http.close();
  return Uri.parse(next!);
}

/// Hands [back] to macOS as a browser would: the system brings it to the
/// app by its `wyrm-studio` scheme.
Future<void> returnToApp(Uri back) async {
  final r = await Process.run('/usr/bin/open', [back.toString()]);
  debugPrint('live: open → ${r.exitCode} ${r.stderr}');
}
