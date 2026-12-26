import 'dart:io';

import 'package:flutter/rendering.dart' show RenderParagraph;
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/indicators/app_icon.dart';
import 'package:ui/indicators/device_os.dart';
import 'package:ui/indicators/unlock_method.dart';
import 'package:ui/pages/access_page.dart';
import 'package:ui/pages/log_in_data.dart';
import 'package:ui/pages/system_data.dart';
import 'package:ui/pages/system_screen.dart';

import '../frames/harness.dart';
import '../frames/sign_in.dart';
import '../frames/unlock.dart';

/// The parts of company sign-in (company-signin.md §1, §2) that no board
/// draws and no golden showed until #269: the Source column of Access ›
/// Users, the System card of access requests, and *Welcome back* of an
/// OpenID Connect account (the card says *via* the method, and its button
/// stands where a password would be asked).
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }
  setUpAll(() => S.load(const Locale('en')));

  void none() {}

  Future<void> shoot(
    WidgetTester tester,
    String name,
    Widget page, {
    Size size = const Size(1440, 1000),
    double ratio = 2,
  }) async {
    tester.view.physicalSize = size * ratio;
    tester.view.devicePixelRatio = ratio;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(page));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 80)),
    );
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 4000));
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  testWidgets('Access › Users, the Source column', (t) {
    const company = UserRowVm(
      name: 'olena.k',
      roles: ['engineer'],
      source: 'Microsoft Entra ID',
    );
    return shoot(
      t,
      'access_users_source',
      AccessPage(
        vm: const AccessVm(
          site: 'plant',
          tab: AccessView.users,
          users: [
            UserRowVm(name: 'admin', roles: ['admin'], devices: 1),
            company,
            UserRowVm(
              name: 'taras',
              roles: ['operator'],
              devices: 2,
              source: 'CORP',
            ),
          ],
          picked: PickedUserVm(user: company),
        ),
        onTab: (_) {},
        onUser: (_) {},
        onAddUser: () {},
        onAddGrant: () {},
        onPick: (_) {},
        onSignIn: (_) {},
      ),
    );
  });

  testWidgets(
    'System, the card of access requests',
    (t) => shoot(
      t,
      'system_access_requests',
      SystemScreen(
        vm: const SystemScreenVm(
          site: 'plant',
          attention: [SysAccessRequests(2), SysNoStandby()],
        ),
        onTab: (_) {},
        onReadBackups: () {},
        onTile: (_) {},
        onAttention: (_) {},
        onMeasure: (_) {},
        onTrafficWindow: (_, _) {},
        onTrafficFollow: none,
        onTrafficReset: none,
        onBanner: none,
        onGuide: (_) {},
        onSource: (_) {},
        onLevel: (_) {},
        onFilter: (_) {},
        onLines: (_) {},
        onAround: (_) {},
        onAuto: (_) {},
        onGetLog: none,
        onCopyLog: none,
        onSaveLog: none,
        onLogLevel: (_) {},
        onClear: none,
        onPutProfile: none,
        onRemoveProfile: (_) {},
        onCopyCommand: (_) {},
        onBrokerUpdate: none,
        onBackUp: none,
        onRestore: none,
        onOpenBackup: (_) {},
        onElsewhere: (_) {},
      ),
      size: const Size(1364, 944),
      ratio: 1,
    ),
  );

  UnlockData oidc(
    UnlockForm form, {
    FallbackWhy? fallback,
    String user = 'olena.k',
  }) => UnlockData(
    form: form,
    fallback: fallback,
    method: UnlockMethod.touchId,
    os: DeviceOs.mac,
    site: 'plant',
    user: user,
    role: 'engineer',
    passwordEveryDays: 30,
    keyShown: true,
    keyAdded: DateTime(2026, 12, 3),
    // told as an age: a fixed date would change the frame with the clock
    lastUsed: DateTime.now().subtract(const Duration(hours: 2, minutes: 5)),
    version: '1.0',
    via: 'Microsoft Entra ID',
    sso: const SsoMethodData(
      id: 'entra',
      label: 'Microsoft Entra ID',
      icon: AppIcon.markMicrosoft,
    ),
  );

  testWidgets(
    'Welcome back of an OpenID Connect account',
    (t) => shoot(
      t,
      'unlock_welcome_oidc',
      signIn(unlock: oidc(UnlockForm.unlock)),
    ),
  );

  testWidgets(
    'Welcome back with a long name and host: both wrap, nothing is cut',
    (t) async {
      await shoot(
        t,
        'unlock_welcome_long',
        signIn(
          broker: const BrokerData(
            text: 'https://wyrm-gateway-02.plant-kyiv.operations.corp.example:8446',
            name: 'plant',
            host: 'wyrm-gateway-02.plant-kyiv.operations.corp.example:8446',
            state: BrokerState.answered,
            ms: 12,
          ),
          unlock: oidc(
            UnlockForm.unlock,
            user: 'oleksandra.kovalenko-shevchenko@operations.corp.example',
          ),
        ),
      );
      for (final text in [
        find.textContaining('oleksandra', findRichText: true),
        find.textContaining('wyrm-gateway-02', findRichText: true),
        find.textContaining('via Microsoft', findRichText: true),
      ]) {
        expect(
          t.renderObject<RenderParagraph>(text.last).didExceedMaxLines,
          isFalse,
        );
      }
    },
  );

  testWidgets(
    'Welcome back of an OpenID Connect account, the fallback',
    (t) => shoot(
      t,
      'unlock_fallback_oidc',
      signIn(
        unlock: oidc(UnlockForm.fallback, fallback: FallbackWhy.lockedOut),
      ),
    ),
  );

  testWidgets(
    'the idle lock of an OpenID Connect account',
    (t) => shoot(t, 'unlock_lock_oidc', lockSso()),
  );

  testWidgets(
    'the idle lock while the sign-in is in the browser: a busy button, '
    'Open the browser again, Cancel',
    (t) => shoot(t, 'unlock_lock_oidc_waiting', lockSso(waiting: true)),
  );

  testWidgets(
    'the idle lock while the sign-in only starts: a busy button and Cancel',
    (t) => shoot(t, 'unlock_lock_oidc_starting', lockSso(starting: true)),
  );

  testWidgets(
    'password_due of an OpenID Connect account names the days of its method',
    (t) => shoot(
      t,
      'unlock_due_oidc',
      signIn(
        unlock: const UnlockData(
          form: UnlockForm.signedOut,
          signedOut: SignedOutWhy.passwordDue,
          method: UnlockMethod.touchId,
          os: DeviceOs.mac,
          site: 'plant',
          user: 'olena.k',
          role: 'engineer',
          passwordEveryDays: 7,
          version: '1.0',
          via: 'Microsoft Entra ID',
          sso: SsoMethodData(
            id: 'entra',
            label: 'Microsoft Entra ID',
            icon: AppIcon.markMicrosoft,
          ),
        ),
      ),
    ),
  );

  testWidgets(
    'the offer of a device key to a company account: its method, its days',
    (t) => shoot(
      t,
      'unlock_offer_company',
      signIn(
        offer: const OfferData(
          method: UnlockMethod.touchId,
          os: DeviceOs.mac,
          biometric: true,
          site: 'plant',
          user: 'olena.k',
          role: 'engineer',
          maxPerUser: 5,
          passwordEveryDays: 7,
          via: 'Microsoft Entra ID',
        ),
      ),
    ),
  );

  testWidgets(
    'Account › Security of a company account: the policy line',
    (t) => shoot(
      t,
      'unlock_app_company',
      security(via: 'Microsoft Entra ID', days: 7),
    ),
  );

  testWidgets(
    'a method of a kind this Studio does not know, under the ways it has',
    (t) => shoot(
      t,
      'sign_in_newer',
      signIn(
        data: signInData(SignInStage.methods, newer: const ['Passkeys']),
      ),
    ),
  );
}
