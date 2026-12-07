// Company sign-in end to end in the real app (ADR 0060, company-signin.md):
// a gateway with an LDAP method and an OpenID Connect method (Keycloak), the
// app on macOS.
//
//   cd studio/app && flutter test integration_test/sign_in_live_test.dart \
//     -d macos --dart-define=WYRM_GATEWAY=https://plant.example:8445 \
//     --dart-define=WYRM_LDAP_LABEL=CORP \
//     --dart-define=WYRM_LDAP_USER=olena.k \
//     --dart-define=WYRM_LDAP_NO_ROLE=iryna.s \
//     --dart-define=WYRM_OIDC_LABEL=Keycloak \
//     --dart-define=WYRM_OIDC_USER=anna --dart-define=WYRM_OIDC_NO_ROLE=bob \
//     --dart-define=WYRM_PASSWORD=… --dart-define=WYRM_ADMIN_PASSWORD=…
//
// WYRM_PASSWORD is the one test password of every company account. The
// test signs in to Keycloak itself (its login form, with its cookies):
// the app opens the system browser as it always does, and the return
// address the gateway gives back is handed to macOS (`open`), which
// brings it to the app by its `wyrm-studio` scheme. Screens go to the
// app's temp folder (`screen <path>`). The test runs in the app's own
// container: it changes the saved gateway and user and pins the gateway's
// CA. At its start it removes the two people without a role and declines
// their open requests, so it runs again on the same gateway.
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:app/common/app_store.dart';
import 'package:app/navigation/leave_on_log_out_action.dart';
import 'package:app/run_env.dart';
import 'package:business/environment.dart';
import 'package:business/redux/session/actions/log_out_action.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wyrm_client/wyrm_client.dart';

// ignore: do_not_use_environment, a test parameter.
const gateway = String.fromEnvironment('WYRM_GATEWAY');
// ignore: do_not_use_environment, a test parameter.
const site = String.fromEnvironment('WYRM_SITE', defaultValue: 'plant');
// ignore: do_not_use_environment, a test parameter.
const ldapLabel = String.fromEnvironment(
  'WYRM_LDAP_LABEL',
  defaultValue: 'CORP',
);
// ignore: do_not_use_environment, a test parameter.
const ldapUser = String.fromEnvironment('WYRM_LDAP_USER');
// ignore: do_not_use_environment, a test parameter.
const ldapNoRole = String.fromEnvironment('WYRM_LDAP_NO_ROLE');
// ignore: do_not_use_environment, a test parameter.
const oidcLabel = String.fromEnvironment(
  'WYRM_OIDC_LABEL',
  defaultValue: 'Keycloak',
);
// ignore: do_not_use_environment, a test parameter.
const oidcUser = String.fromEnvironment('WYRM_OIDC_USER');
// ignore: do_not_use_environment, a test parameter.
const oidcNoRole = String.fromEnvironment('WYRM_OIDC_NO_ROLE');
// ignore: do_not_use_environment, a test parameter.
const password = String.fromEnvironment('WYRM_PASSWORD');
// ignore: do_not_use_environment, a test parameter.
const adminPassword = String.fromEnvironment('WYRM_ADMIN_PASSWORD');

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  Future<void> settle(WidgetTester tester, [int ms = 1500]) async {
    for (var i = 0; i < ms ~/ 100; i++) {
      await tester.pump(const Duration(milliseconds: 100));
    }
  }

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

  Future<void> until(
    WidgetTester tester,
    Finder what, {
    int seconds = 20,
  }) async {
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

  Future<WyrmGateway> admin() => WyrmGateway.login(
    Uri.parse(gateway),
    user: 'admin',
    password: adminPassword,
    method: 'local',
    http: loose(),
  );

  /// Signs [user] in on Keycloak's login form at [url] and follows the
  /// redirects to the gateway's callback; returns where the gateway sends
  /// the browser back to (the app's `wyrm-studio://sso?…`).
  Future<Uri> idpSignIn(String url, String user) async {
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

  /// Hands [back] to macOS as a browser would: the system brings it to
  /// the app by its `wyrm-studio` scheme.
  Future<void> returnToApp(Uri back) async {
    final r = await Process.run('/usr/bin/open', [back.toString()]);
    debugPrint('live: open → ${r.exitCode} ${r.stderr}');
  }

  testWidgets('company sign-in: LDAP, OpenID Connect, no role, Access', (
    tester,
  ) async {
    await runEnv(await Environment.dev());
    await settle(tester, 3500);
    final store = AppStore.of(
      tester.element(find.byType(Router<Object>).first),
    );
    Future<void> logOut() async {
      await store.dispatchAndWait(LeaveOnLogOutAction(LogOutAction()));
      await settle(tester, 3000);
    }

    if (store.state.session.token != null) {
      await logOut();
    }
    // The two people without a role start without one and without an
    // open request, so the test runs again on the same gateway.
    final reset = await admin();
    for (final r in await reset.accessRequests()) {
      if ([ldapNoRole, oidcNoRole].contains(r.user) &&
          r.state == AccessRequestState.open) {
        await reset.declineAccess(r.id);
      }
    }
    for (final u in [ldapNoRole, oidcNoRole]) {
      try {
        await reset.removeUser(u);
      } on WyrmException {
        // not known yet: nothing to remove
      }
    }

    // 1. The gateway: found on this network, its CA code checked once and
    // pinned (ADR 0050 §2.3); the probe then reads /api/info.
    await shot(tester, 's00_start');
    final away = find.text('Another account or gateway');
    if (away.evaluate().isNotEmpty) {
      await tester.tap(away.first);
      await settle(tester);
    }
    await until(tester, find.byType(EditableText), seconds: 30);
    final host = Uri.parse(gateway);
    await tester.tap(find.text('Find on this network'));
    await settle(tester, 9500);
    if (find.text(site).evaluate().isEmpty) {
      final range = find.byWidgetPredicate(
        (w) =>
            w is EditableText &&
            RegExp(r'^[\d.]+/\d+$').hasMatch(w.controller.text),
      );
      await tester.enterText(range.first, host.host);
      final ports = find.byWidgetPredicate(
        (w) =>
            w is EditableText && RegExp(r'^\d+$').hasMatch(w.controller.text),
      );
      await tester.enterText(ports.last, '${host.port}');
      await settle(tester, 400);
      await tester.tap(find.text('Probe'));
      await settle(tester, 4000);
    }
    await until(tester, find.text(site));
    await settle(tester, 3000);
    await shot(tester, 's01a_found');
    await tester.tap(find.text(site).first);
    await settle(tester, 2000);
    if (find.textContaining('check its certificate').evaluate().isNotEmpty) {
      await shot(tester, 's01b_trust');
      await tester.tap(find.textContaining('It matches'));
      await settle(tester, 4000);
    }
    final fields = find.byType(EditableText);
    await tester.enterText(fields.at(0), gateway);
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await settle(tester, 5000);
    await shot(tester, 's01_gateway');
    // The found list stays open after the pick, and while it is open the
    // form is the compact one, without the company sign-in: close it.
    await tester.tap(find.text('Find on this network'));
    await settle(tester, 2000);
    await until(tester, find.text('Continue with $oidcLabel'));
    await shot(tester, 's02_methods');

    // 2. LDAP with a mapped group: the role comes from the directory.
    Future<void> ldapLogIn(String user) async {
      await tester.tap(find.text('$ldapLabel directory').first);
      await settle(tester, 800);
      final f = find.byType(EditableText);
      await tester.enterText(f.at(1), user);
      await tester.enterText(f.at(2), password);
      await settle(tester, 300);
      await tester.tap(find.text('Log in').last, warnIfMissed: false);
    }

    await ldapLogIn(ldapUser);
    await until(tester, find.textContaining('Welcome'), seconds: 30);
    await shot(tester, 's03_ldap_welcome');
    for (var i = 0; i < 40 && store.state.session.token == null; i++) {
      await settle(tester, 500);
    }
    debugPrint('live: ldap $ldapUser in ${store.state.session.token != null}');
    await settle(tester, 6000);
    await shot(tester, 's04_ldap_home');
    await logOut();

    // 3. LDAP without a role: ask, an admin gives one, the app goes on.
    await until(tester, find.text('Continue with $oidcLabel'));
    await ldapLogIn(ldapNoRole);
    await until(tester, find.textContaining('You have no role'), seconds: 30);
    await shot(tester, 's05_no_role');
    await tester.enterText(
      find.byType(EditableText).last,
      'Commissioning line 2 this week.',
    );
    await tester.tap(find.text('Ask for access'));
    await until(tester, find.text('Waiting for an administrator'));
    await shot(tester, 's06_asked');
    final gw = await admin();
    final open = (await gw.accessRequests())
        .where(
          (r) => r.user == ldapNoRole && r.state == AccessRequestState.open,
        )
        .toList();
    expect(open, isNotEmpty, reason: 'the admin sees the request');
    await gw.giveAccess(open.first.id, 'viewer');
    debugPrint('live: admin gave viewer to $ldapNoRole');
    await until(tester, find.textContaining('Welcome'), seconds: 60);
    await shot(tester, 's07_given_welcome');
    await settle(tester, 6000);
    await logOut();

    // 4. OpenID Connect: the button, the browser, back by the scheme.
    Future<void> oidcLogIn(String user) async {
      await until(tester, find.text('Continue with $oidcLabel'));
      await tester.tap(find.text('Continue with $oidcLabel'));
      await until(tester, find.text('Finish signing in in your browser'));
      await shot(tester, 's08_sso_waiting_$user');
      final url = store.state.ssoAttempt.url;
      expect(url, isNotNull, reason: 'the attempt has its IdP address');
      final back = await idpSignIn(url!, user);
      debugPrint('live: back to ${back.scheme}://${back.host}${back.path}');
      await returnToApp(back);
    }

    await oidcLogIn(oidcUser);
    await until(tester, find.textContaining('Welcome'), seconds: 60);
    await shot(tester, 's09_oidc_welcome');
    await settle(tester, 6000);
    await logOut();

    // 5. OpenID Connect without a role: ask, then the admin answers in
    // Access › Sign-in.
    await oidcLogIn(oidcNoRole);
    await until(tester, find.textContaining('You have no role'), seconds: 60);
    await shot(tester, 's10_oidc_no_role');
    await tester.enterText(
      find.byType(EditableText).last,
      'I read the boilers on Thursdays.',
    );
    await tester.tap(find.text('Ask for access'));
    await until(tester, find.text('Waiting for an administrator'));
    await tester.tap(find.text('Sign out').last);
    await settle(tester, 3000);

    // 6. The local administrator (admins_only) opens Access › Sign-in.
    await until(tester, find.text('Continue with $oidcLabel'));
    await tester.tap(find.text('Local administrator').first);
    await settle(tester, 800);
    final f = find.byType(EditableText);
    await tester.enterText(f.at(1), 'admin');
    await tester.enterText(f.at(2), adminPassword);
    await tester.tap(find.text('Log in').last, warnIfMissed: false);
    for (var i = 0; i < 60 && store.state.session.token == null; i++) {
      await settle(tester, 500);
    }
    await settle(tester, 8000);
    if (find.text('Not now').evaluate().isNotEmpty) {
      await tester.tap(find.text('Not now').first);
      await settle(tester, 5000);
    }
    await shot(tester, 's11_admin_home');
    final access = find.text('Access');
    if (access.evaluate().isNotEmpty) {
      await tester.tap(access.first);
      await settle(tester, 3000);
      final tab = find.text('Sign-in');
      if (tab.evaluate().isNotEmpty) {
        await tester.tap(tab.first);
        await settle(tester, 4000);
      }
      await shot(tester, 's12_access_sign_in');
      final give = find.text('Give the role');
      if (give.evaluate().isNotEmpty) {
        await tester.ensureVisible(give.first);
        await settle(tester, 500);
        await shot(tester, 's13_requests');
        await tester.tap(give.first);
        await settle(tester, 4000);
        await shot(tester, 's14_given');
      } else {
        debugPrint('live: no Give the role button on Access › Sign-in');
      }
    }
    final asked = (await (await admin()).accessRequests())
        .where((r) => r.user == oidcNoRole)
        .map((r) => r.state)
        .toList();
    debugPrint('live: requests of $oidcNoRole: $asked');
    await logOut();
  }, skip: gateway.isEmpty);
}
