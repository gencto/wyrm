// The administrator sets company sign-in up in the real app (ADR 0060,
// company-signin.md §2): Access › Sign-in on a gateway that starts with no
// company method, an LDAP directory and an OpenID Connect IdP (Keycloak).
//
//   cd studio/app && flutter test \
//     integration_test/sign_in_admin_live_test.dart -d macos \
//     --dart-define=WYRM_PHASE=add \
//     --dart-define=WYRM_GATEWAY=https://plant.example:8445 \
//     --dart-define=WYRM_ADMIN_PASSWORD=… --dart-define=WYRM_PASSWORD=… \
//     --dart-define=WYRM_LDAP_URL=ldaps://dc1.corp.example:636 \
//     --dart-define=WYRM_LDAP_CA_B64=<the directory's CA PEM, base64> \
//     --dart-define=WYRM_LDAP_BIND_DN=cn=wyrm,ou=service,dc=corp,dc=example \
//     --dart-define=WYRM_LDAP_BIND_PASSWORD=… \
//     --dart-define=WYRM_LDAP_USER_BASE=ou=people,dc=corp,dc=example \
//     --dart-define=WYRM_LDAP_GROUP_BASE=ou=groups,dc=corp,dc=example \
//     --dart-define=WYRM_OIDC_ISSUER=https://idp.example/realms/wyrm \
//     --dart-define=WYRM_OIDC_CLIENT_ID=wyrm-plant \
//     --dart-define=WYRM_OIDC_SECRET=…
//
// Phase `add` removes the gateway's methods CORP (`corp`) and Keycloak
// (`kc`) first, then adds both through the forms, tests them, maps the
// groups OT-Engineers → engineer and OT-Operators → operator, and checks
// that the log-in page offers both. Phase `change` edits the LDAP label,
// removes Keycloak and checks the log-in page again. Phase `switch` turns
// Keycloak off (its button goes, a sign-in through it is refused, CORP
// stays) and on again; it needs both methods (after `add`). The directory needs
// the people of sign_in_live_test.dart; WYRM_PASSWORD is theirs. The test
// runs in the app's own container (saved gateway, user, pins).
import 'dart:convert';

import 'package:app/common/app_store.dart';
import 'package:app/navigation/leave_on_log_out_action.dart';
import 'package:app/run_env.dart';
import 'package:business/environment.dart';
import 'package:business/redux/session/actions/log_out_action.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/inputs/switch_row.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'live_support.dart';

// ignore: do_not_use_environment, a test parameter.
const phase = String.fromEnvironment('WYRM_PHASE', defaultValue: 'add');
// ignore: do_not_use_environment, a test parameter.
const gateway = String.fromEnvironment('WYRM_GATEWAY');
// ignore: do_not_use_environment, a test parameter.
const adminPassword = String.fromEnvironment('WYRM_ADMIN_PASSWORD');
// ignore: do_not_use_environment, a test parameter.
const password = String.fromEnvironment('WYRM_PASSWORD');
// ignore: do_not_use_environment, a test parameter.
const ldapUrl = String.fromEnvironment('WYRM_LDAP_URL');
// ignore: do_not_use_environment, a test parameter.
const ldapCaB64 = String.fromEnvironment('WYRM_LDAP_CA_B64');
// ignore: do_not_use_environment, a test parameter.
const bindDn = String.fromEnvironment('WYRM_LDAP_BIND_DN');
// ignore: do_not_use_environment, a test parameter.
const bindPassword = String.fromEnvironment('WYRM_LDAP_BIND_PASSWORD');
// ignore: do_not_use_environment, a test parameter.
const userBase = String.fromEnvironment('WYRM_LDAP_USER_BASE');
// ignore: do_not_use_environment, a test parameter.
const groupBase = String.fromEnvironment('WYRM_LDAP_GROUP_BASE');
// ignore: do_not_use_environment, a test parameter.
const issuer = String.fromEnvironment('WYRM_OIDC_ISSUER');
// ignore: do_not_use_environment, a test parameter.
const clientId = String.fromEnvironment('WYRM_OIDC_CLIENT_ID');
// ignore: do_not_use_environment, a test parameter.
const clientSecret = String.fromEnvironment('WYRM_OIDC_SECRET');

const ldapUser = 'olena.k';
const oidcUser = 'anna';
const maps = {'OT-Engineers': 'engineer', 'OT-Operators': 'operator'};

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  /// The text field of a form row, by the row's id (its focus node's
  /// label, `SignInField.name`).
  Finder field(String id) => find.byWidgetPredicate(
    (w) => w is EditableText && w.focusNode.debugLabel == id,
  );

  Future<void> put(WidgetTester tester, String id, String text) async {
    final f = field(id);
    await tester.ensureVisible(f);
    await tester.enterText(f, text);
    await tester.pump();
  }

  Future<void> choose(WidgetTester tester, String id, String label) async {
    final box = find.byKey(ValueKey('$id/choice'));
    await tester.ensureVisible(box);
    await tester.tap(box);
    await settle(tester, 800);
    await tester.tap(find.text(label).last);
    await settle(tester, 800);
  }

  /// Sends the open form by its button (the form's title) and waits for
  /// the dialog to close.
  Future<void> submit(WidgetTester tester, String title) async {
    final button = find.widgetWithText(ButtonStyleButton, title);
    final target = button.evaluate().isNotEmpty
        ? button.last
        : find.text(title).last;
    await tester.ensureVisible(target);
    await tester.tap(target, warnIfMissed: false);
    for (var i = 0; i < 100; i++) {
      await tester.pump(const Duration(milliseconds: 200));
      if (find.byType(Dialog).evaluate().isEmpty) {
        return;
      }
    }
    await shot(tester, 'fail_${DateTime.now().millisecondsSinceEpoch}');
    fail('the form "$title" did not close');
  }

  Future<void> deed(WidgetTester tester, String title) async {
    final d = find.text(title);
    await until(tester, d);
    await tester.ensureVisible(d.first);
    await settle(tester, 600);
    await tester.tap(d.first);
    await settle(tester, 1200);
  }

  Future<List<SignInOption>> offered() async {
    final http = loose();
    try {
      return (await WyrmGateway.gatewayInfo(
        Uri.parse(gateway),
        http: http,
      )).signIn;
    } finally {
      http.close(force: true);
    }
  }

  testWidgets('Access › Sign-in: $phase', (tester) async {
    if (phase == 'add') {
      // A gateway without the two methods: they are added below.
      final gw = await adminOf(gateway, adminPassword);
      for (final id in ['corp', 'kc']) {
        try {
          await gw.removeSignInMethod(id);
        } on WyrmException {
          // not there
        }
      }
    }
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
    final away = find.text('Another account or gateway');
    if (away.evaluate().isNotEmpty) {
      await tester.tap(away.first);
      await settle(tester);
    }

    // The local administrator logs in.
    await until(tester, find.byType(EditableText), seconds: 30);
    await tester.enterText(find.byType(EditableText).at(0), gateway);
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await settle(tester, 5000);
    final local = find.text('Local administrator');
    if (local.evaluate().isNotEmpty) {
      await tester.tap(local.first);
      await settle(tester, 800);
    }
    final f = find.byType(EditableText);
    await tester.enterText(f.at(1), 'admin');
    await tester.enterText(f.at(2), adminPassword);
    await shot(tester, '${phase}_00_log_in');
    await tester.tap(find.text('Log in').last, warnIfMissed: false);
    for (var i = 0; i < 60 && store.state.session.token == null; i++) {
      await settle(tester, 500);
    }
    expect(store.state.session.token, isNotNull, reason: 'admin logged in');
    await settle(tester, 8000);
    if (find.text('Not now').evaluate().isNotEmpty) {
      await tester.tap(find.text('Not now').first);
      await settle(tester, 5000);
    }
    await tester.tap(find.text('Access').first);
    await settle(tester, 3000);
    await tester.tap(find.text('Sign-in').first);
    await settle(tester, 4000);

    if (phase == 'add') {
      await shot(tester, 'add_01_empty');

      // LDAP.
      await tester.tap(find.text('Add LDAP').first);
      await settle(tester);
      await put(tester, 'id', 'corp');
      await put(tester, 'label', 'CORP');
      await put(tester, 'urls', ldapUrl);
      await choose(tester, 'tls', 'LDAPS');
      await put(tester, 'caPem', utf8.decode(base64.decode(ldapCaB64)));
      await put(tester, 'bindDn', bindDn);
      await put(tester, 'secret', bindPassword);
      await put(tester, 'userBase', userBase);
      await put(
        tester,
        'userFilter',
        '(&(objectClass=inetOrgPerson)(uid={user}))',
      );
      await choose(tester, 'groupsBy', 'groups that list the person as member');
      await put(tester, 'groupBase', groupBase);
      // Nested groups read by the Active Directory rule (IN_CHAIN), which
      // OpenLDAP does not know: off for a plain directory.
      final nested = find.descendant(
        of: find
            .ancestor(
              of: find.text('Nested groups'),
              matching: find.byType(Row),
            )
            .first,
        matching: find.byType(AppSwitch),
      );
      await tester.ensureVisible(nested);
      if (tester.widget<AppSwitch>(nested).value) {
        await tester.tap(nested);
        await settle(tester, 500);
      }
      await shot(tester, 'add_02_ldap_form');
      await submit(tester, 'Add LDAP');
      await until(tester, find.text('CORP'));
      await tester.tap(find.text('CORP').first);
      await settle(tester, 2000);
      await shot(tester, 'add_03_ldap_picked');

      await deed(tester, 'Test the connection');
      await settle(tester, 4000);
      await shot(tester, 'add_04_ldap_test');

      await deed(tester, 'Test with a user');
      await put(tester, 'user', ldapUser);
      await put(tester, 'secret', password);
      await submit(tester, 'Test with a user');
      await settle(tester, 4000);
      await shot(tester, 'add_05_ldap_test_user_unmapped');

      for (final MapEntry(key: group, value: role) in maps.entries) {
        await deed(tester, 'Map a group');
        await put(tester, 'group', group);
        await choose(tester, 'role', role);
        await submit(tester, 'Map a group');
        await until(tester, find.textContaining(group));
      }
      await deed(tester, 'Test with a user');
      await put(tester, 'user', ldapUser);
      await put(tester, 'secret', password);
      await submit(tester, 'Test with a user');
      await until(tester, find.textContaining('would get engineer'));
      await shot(tester, 'add_06_ldap_mapped');

      // OpenID Connect.
      await tester.tap(find.text('Add OpenID Connect').first);
      await settle(tester);
      await put(tester, 'id', 'kc');
      await put(tester, 'label', 'Keycloak');
      await put(tester, 'issuer', issuer);
      await put(tester, 'clientId', clientId);
      await put(tester, 'secret', clientSecret);
      await put(tester, 'nameClaim', 'preferred_username');
      await put(tester, 'groupsClaim', 'groups');
      await shot(tester, 'add_07_oidc_form');
      await submit(tester, 'Add OpenID Connect');
      await until(tester, find.text('Keycloak'));
      await tester.tap(find.text('Keycloak').first);
      await settle(tester, 2000);
      await deed(tester, 'Test the connection');
      await settle(tester, 4000);
      await shot(tester, 'add_08_oidc_test');
      for (final MapEntry(key: group, value: role) in maps.entries) {
        await deed(tester, 'Map a group');
        await put(tester, 'group', group);
        await choose(tester, 'role', role);
        await submit(tester, 'Map a group');
        await until(tester, find.textContaining(group));
      }

      // Sign in as you to test: the IdP's answer, no session.
      await deed(tester, 'Sign in as you to test');
      String? url;
      for (var i = 0; i < 50 && url == null; i++) {
        await settle(tester, 200);
        url = store.state.ssoAttempt.url;
      }
      expect(url, isNotNull, reason: 'the test sign-in started');
      await returnToApp(await idpSignIn(url!, oidcUser, password));
      await until(
        tester,
        find.textContaining('would get engineer'),
        seconds: 30,
      );
      await shot(tester, 'add_09_oidc_test_as_you');

      final ids = [for (final o in await offered()) o.id];
      debugPrint('live: offered $ids');
      expect(ids, containsAll(['corp', 'kc']));

      await logOut();
      await until(tester, find.text('Continue with Keycloak'));
      expect(find.text('CORP directory'), findsWidgets);
      await shot(tester, 'add_10_log_in_page');
    } else if (phase == 'switch') {
      // Keycloak off: offered to nobody, a start refused; then on again.
      Future<bool> starts() async {
        final http = loose();
        try {
          await WyrmGateway.ssoStart(
            Uri.parse(gateway),
            'kc',
            returnTo: 'wyrm-studio://sso',
            challenge: base64Url
                .encode(List<int>.generate(32, (i) => i))
                .replaceAll('=', ''),
            http: http,
          );
          return true;
        } on WyrmException catch (e) {
          debugPrint('live: kc start refused: $e');
          return false;
        } finally {
          http.close(force: true);
        }
      }

      expect(await starts(), isTrue, reason: 'on before the test');
      await until(tester, find.text('Keycloak'));
      await tester.tap(find.text('Keycloak').first);
      await settle(tester, 2000);
      await deed(tester, 'Turn the method off');
      await until(tester, find.text('Turn Keycloak off?'));
      await shot(tester, 'switch_01_ask');
      await tester.tap(find.text('Turn off').last);
      await settle(tester, 3000);
      await until(tester, find.text('Turn the method on'));
      await shot(tester, 'switch_02_off');
      expect([for (final o in await offered()) o.id], ['corp']);
      expect(await starts(), isFalse, reason: 'a method that is off');

      await logOut();
      await until(tester, find.text('CORP directory'));
      expect(find.text('Continue with Keycloak'), findsNothing);
      await shot(tester, 'switch_03_log_in_page');

      // On again through the API: the button comes back.
      final gw = await adminOf(gateway, adminPassword);
      final kc = (await gw.signInSettings()).methods.firstWhere(
        (m) => m.id == 'kc',
      );
      await gw.editSignInMethod(
        (kc as OidcMethodRecord).copyWith(enabled: true),
      );
      expect([for (final o in await offered()) o.id], ['corp', 'kc']);
      expect(await starts(), isTrue, reason: 'on again');
    } else {
      // Edit the LDAP label and remove Keycloak.
      await until(tester, find.text('CORP'));
      await tester.tap(find.text('CORP').first);
      await settle(tester, 2000);
      await deed(tester, 'Edit the method');
      await put(tester, 'label', 'CORP AD');
      await submit(tester, 'Edit the method');
      await until(tester, find.text('CORP AD'));
      await shot(tester, 'change_01_edited');
      expect(
        [for (final o in await offered()) o.label],
        contains('CORP AD'),
      );

      await tester.tap(find.text('Keycloak').first);
      await settle(tester, 2000);
      await deed(tester, 'Remove the method');
      await tester.tap(find.text('Remove').last);
      await settle(tester, 3000);
      await shot(tester, 'change_02_removed');
      final ids = [for (final o in await offered()) o.id];
      debugPrint('live: offered $ids');
      expect(ids, ['corp']);

      await logOut();
      await until(tester, find.text('CORP AD directory'));
      expect(find.text('Continue with Keycloak'), findsNothing);
      await shot(tester, 'change_03_log_in_page');
    }
  }, skip: gateway.isEmpty);
}
