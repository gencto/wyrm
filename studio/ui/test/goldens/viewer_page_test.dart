import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/buttons/sso_button.dart';
import 'package:ui/overlays/confirm_dialog.dart';
import 'package:ui/pages/viewer_log_in_page.dart';
import 'package:ui/theme/common.dart';

import '../frames/harness.dart';

/// The page of a shared view in a browser (ADR 0057, ADR 0078): the log-in
/// with a company sign-in, the end of the session Studio opened it with;
/// and what Studio asks before it opens one whose actions will not run.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  setUpAll(() => S.load(const Locale('en')));

  Future<void> shoot(WidgetTester tester, String name, Widget page) async {
    tester.view.physicalSize = const Size(1800, 1400);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      frame(
        page,
        theme: darkTheme().copyWith(platform: TargetPlatform.macOS),
      ),
    );
    await tester.pumpAndSettle();
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  testWidgets(
    'viewer page: the log-in with a company sign-in',
    (t) => shoot(
      t,
      'viewer_page_log_in',
      ViewerLogInPage(
        vm: ViewerLogInVm(
          onLogIn: (_, _) {},
          methods: [
            SsoButtonVm(
              id: 'corp',
              label: S.current.signInContinueWith('Keycloak'),
              icon: .markKeycloak,
            ),
          ],
          onMethod: (_) {},
        ),
      ),
    ),
  );

  testWidgets(
    'viewer page: the session ended',
    (t) => shoot(t, 'viewer_page_ended', ViewerSessionEnded(onLogIn: () {})),
  );

  testWidgets(
    'Open in browser: the actions that will not run there',
    (t) => shoot(
      t,
      'viewer_page_unserved',
      ConfirmDialog(
        title: S.current.viewsUnservedTitle,
        message: S.current.viewsUnservedMessage(
          'wy/plant/downstream/alarm ack_all\n'
          'wy/plant/dataflows/* trigger',
        ),
        confirm: S.current.viewsUnservedOpen,
        cancel: S.current.cancel,
        danger: false,
      ),
    ),
  );
}
