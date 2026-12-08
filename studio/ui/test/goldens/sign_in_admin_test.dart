import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../frames/harness.dart';
import '../frames/sign_in_admin.dart';

/// The boards of Access › Sign-in (company-signin.md §2), one golden each,
/// at the canvas's 1440 × 1000 and 2×, as the log-in goldens. The
/// references are drawn on macOS:
/// `flutter test --update-goldens test/goldens/sign_in_admin_test.dart`.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  setUpAll(() => S.load(const Locale('en')));

  Future<void> shoot(
    WidgetTester tester,
    String name,
    Widget page, {
    double height = 2000,
  }) async {
    tester.view.physicalSize = Size(2880, height);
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

  testWidgets(
    'SignInMethods',
    (t) => shoot(t, 'sign_in_methods', signInAdmin(.methods)),
  );
  testWidgets(
    'SignInLdap',
    (t) => shoot(t, 'sign_in_ldap', signInAdmin(.ldap)),
  );
  testWidgets(
    'SignInLdap, turned off',
    (t) => shoot(t, 'sign_in_off', signInAdmin(.ldap, corpOff: true)),
  );
  testWidgets(
    'SignInLdap, groups read directly',
    (t) => shoot(t, 'sign_in_ldap_warn', signInAdmin(.ldap, ldapWarn: true)),
  );
  testWidgets(
    'SignInMethods, attributes',
    // tall: the inspector's Attributes group and Check a person are drawn
    (t) => shoot(
      t,
      'sign_in_attrs',
      signInAdmin(.methods, attrs: true),
      height: 4900,
    ),
  );
  testWidgets(
    'SignInLdap, attributes',
    (t) => shoot(t, 'sign_in_ldap_attrs', signInAdmin(.ldap, attrs: true)),
  );
  testWidgets(
    'SignInLocal',
    (t) => shoot(t, 'sign_in_local', signInAdmin(.local)),
  );
  testWidgets(
    'SignInRequests',
    (t) => shoot(t, 'sign_in_requests', signInAdmin(.requests, answered: true)),
  );
}
