import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../frames/harness.dart';
import '../frames/sign_in.dart';

/// The boards of the row *Company sign-in* (company-signin.md §1), one
/// golden each, at the canvas's 1440 × 1000 and 2×, every animation paused
/// 4 s in, as the login goldens. The references are drawn on macOS:
/// `flutter test --update-goldens test/goldens/sign_in_test.dart`.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  setUpAll(() => S.load(const Locale('en')));

  Future<void> shoot(WidgetTester tester, String name, Widget page) async {
    tester.view.physicalSize = const Size(2880, 2000);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(page));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 80)),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 4000));
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  testWidgets('SignIn', (t) => shoot(t, 'sign_in', signIn()));
  testWidgets(
    'SignInWaiting',
    (t) => shoot(t, 'sign_in_waiting', signIn(stage: .waiting)),
  );
  testWidgets(
    'SignInSsoOnly',
    (t) => shoot(t, 'sign_in_sso_only', signIn(stage: .ssoOnly)),
  );
  testWidgets(
    'SignInLdapDown',
    (t) => shoot(t, 'sign_in_ldap_down', signIn(stage: .ldapDown)),
  );
  testWidgets(
    'SignInIdpDown',
    (t) => shoot(t, 'sign_in_idp_down', signIn(stage: .idpDown)),
  );
  testWidgets(
    'SignInNoRole',
    (t) => shoot(t, 'sign_in_no_role', signIn(stage: .noRole)),
  );
  testWidgets(
    'SignInAsked',
    (t) => shoot(t, 'sign_in_asked', signIn(stage: .asked)),
  );
  testWidgets(
    'SignInWelcome',
    (t) => shoot(t, 'sign_in_welcome', signIn(stage: .welcome)),
  );
}
