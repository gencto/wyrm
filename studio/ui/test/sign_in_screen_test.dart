import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/buttons/log_in_button.dart';
import 'package:ui/buttons/sso_button.dart';
import 'package:ui/containers/no_role_panel.dart';
import 'package:ui/containers/sso_waiting_card.dart';
import 'package:ui/indicators/app_icon.dart';
import 'package:ui/indicators/device_os.dart';
import 'package:ui/indicators/unlock_method.dart';
import 'package:ui/inputs/kind_switch_form_field.dart';
import 'package:ui/pages/log_in_data.dart';

import 'frames/harness.dart';
import 'frames/sign_in.dart';

/// The log-in page of a gateway with company sign-in
/// (company-signin.md §1): every row of its table and every answer, drawn
/// from the typed values and read back as the person reads them.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<void> show(WidgetTester tester, Widget page) async {
    tester.view.physicalSize = const Size(2880, 2400);
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(page));
    await tester.pump(const Duration(seconds: 2));
  }

  LogInButton logIn(WidgetTester t) => t.widget(find.byType(LogInButton));
  SsoButtonVm sso(WidgetTester t) =>
      t.widget<SsoButton>(find.byType(SsoButton)).vm;

  testWidgets('OIDC and LDAP, admins only: the board SignIn', (t) async {
    final taps = SignInTaps();
    await show(t, signIn(taps: taps));

    expect(find.text('Continue with Microsoft Entra ID'), findsOneWidget);
    expect(sso(t).tall, isFalse);
    expect(find.text('or with a password'), findsOneWidget);
    expect(find.text('CORP directory'), findsOneWidget);
    expect(find.text('Local administrator'), findsOneWidget);
    expect(find.text('CORP user'), findsOneWidget);
    expect(
      find.text('Your Windows sign-in name, with or without the domain.'),
      findsOneWidget,
    );
    // The company button is the main way.
    expect(logIn(t).outlined, isTrue);
    expect(
      find.text(
        'plant · answered in 12 ms · sign-in: Microsoft Entra ID, '
        'CORP directory, local administrators',
      ),
      findsOneWidget,
    );
    expect(find.text('Local administrator account'), findsNothing);

    await t.tap(find.text('Continue with Microsoft Entra ID'));
    await t.tap(find.text('Local administrator'));
    await t.tap(find.byType(LogInButton));
    expect(taps.sso, ['entra']);
    expect(taps.kinds, [null]);
    expect(taps.logIns, 1);
  });

  testWidgets('the local kind says who has such an account', (t) async {
    final taps = SignInTaps();
    await show(t, signIn(local: true, taps: taps));

    expect(find.text('Local user'), findsOneWidget);
    expect(
      find.textContaining('Only administrators of plant have local accounts'),
      findsOneWidget,
    );
    await t.tap(find.text('CORP directory'));
    expect(taps.kinds, ['corp']);
  });

  testWidgets('LDAP only: the switch and a primary Log in', (t) async {
    await show(
      t,
      signIn(
        data: SignInData(
          site: 'plant',
          sso: const IListConst([]),
          directories: [const DirectoryData(id: 'corp', label: 'CORP')].lock,
          local: LocalAccounts.everyone,
          directory: 'corp',
        ),
      ),
    );

    expect(find.byType(SsoButton), findsNothing);
    expect(find.text('or with a password'), findsNothing);
    expect(find.byType(KindSwitchFormField), findsOneWidget);
    expect(find.text('Local account'), findsOneWidget);
    expect(logIn(t).outlined, isFalse);
  });

  testWidgets('OIDC only: a tall button and the link to local accounts', (
    t,
  ) async {
    final taps = SignInTaps();
    await show(t, signIn(stage: .ssoOnly, taps: taps));

    expect(sso(t).tall, isTrue);
    expect(find.byType(LogInButton), findsNothing);
    expect(find.byType(KindSwitchFormField), findsNothing);
    expect(
      find.textContaining('sign-in: Microsoft Entra ID, local administrators'),
      findsOneWidget,
    );
    await t.tap(find.text('Local administrator account'));
    expect(taps.kinds, [null]);

    // The link opened the form: local accounts only, `Log in` primary.
    await show(t, signIn(stage: .ssoOnly, localOpen: true));
    expect(sso(t).tall, isFalse);
    expect(find.text('Local administrator'), findsOneWidget);
    expect(find.text('CORP directory'), findsNothing);
    expect(find.text('Local administrator account'), findsNothing);
    expect(logIn(t).outlined, isFalse);
  });

  testWidgets('local: off shows no local tab and no link', (t) async {
    await show(t, signIn(accounts: .off));
    expect(find.text('Local administrator'), findsNothing);
    expect(find.text('Local account'), findsNothing);
    expect(find.textContaining('local administrators'), findsNothing);

    await show(t, signIn(stage: .ssoOnly, accounts: .off));
    expect(find.text('Local administrator account'), findsNothing);
    expect(find.byType(LogInButton), findsNothing);
  });

  testWidgets('directory_unreachable: the notice, the switch stays', (t) async {
    await show(t, signIn(stage: .ldapDown));

    expect(find.text('The CORP directory does not answer'), findsOneWidget);
    expect(
      find.text(
        'plant could not reach the directory in 5 s. Your password was not '
        'checked. Use Microsoft Entra ID or a local administrator account.',
      ),
      findsOneWidget,
    );
    expect(find.byType(KindSwitchFormField), findsOneWidget);
    expect(logIn(t).outlined, isFalse);

    // A gateway that says no time is not given one.
    await show(t, signIn(refusal: const DirectoryDown(label: 'CORP')));
    expect(
      find.textContaining('plant could not reach the directory. Your'),
      findsOneWidget,
    );
  });

  testWidgets('idp_unreachable: the button off, Log in primary', (t) async {
    final taps = SignInTaps();
    await show(t, signIn(stage: .idpDown, taps: taps));

    expect(sso(t).down, isTrue);
    expect(
      find.text(
        'plant cannot reach Microsoft Entra ID. Use your CORP password '
        'below or a local administrator account.',
      ),
      findsOneWidget,
    );
    expect(logIn(t).outlined, isFalse);
    await t.tap(find.text('Continue with Microsoft Entra ID'));
    expect(taps.sso, isEmpty);
  });

  testWidgets('the refusals of a password, one line each', (t) async {
    await show(t, signIn(local: true, refusal: const LocalNotAllowed()));
    expect(
      find.text(
        'Only administrators of plant log in with a local account here. '
        'Use Microsoft Entra ID or CORP directory.',
      ),
      findsOneWidget,
    );

    await show(t, signIn(refusal: const AccountDisabled()));
    expect(
      find.text('An administrator of plant turned this account off.'),
      findsOneWidget,
    );

    await show(t, signIn(refusal: const NameClash('olena.k')));
    expect(
      find.text(
        'olena.k is already a local account on plant. Ask an administrator.',
      ),
      findsOneWidget,
    );

    // A wrong password stays one line that names neither part.
    await show(t, signIn(wrong: true));
    expect(find.textContaining('User or password is wrong.'), findsOneWidget);
  });

  testWidgets('the browser sign-in waits in a card of three steps', (t) async {
    final taps = SignInTaps();
    await show(t, signIn(stage: .waiting, taps: taps));

    expect(find.byType(SsoWaitingCard), findsOneWidget);
    expect(find.byType(LogInButton), findsNothing);
    expect(find.text('Finish signing in in your browser'), findsOneWidget);
    expect(
      find.text('Opened Microsoft Entra ID in your browser'),
      findsOneWidget,
    );
    expect(
      find.text(
        'Waiting for Microsoft Entra ID (password, MFA as your company '
        'asks)…',
      ),
      findsOneWidget,
    );
    expect(find.text('Studio gets its session from plant'), findsOneWidget);
    expect(
      find.textContaining('Studio never sees your company password.'),
      findsOneWidget,
    );

    await t.tap(find.text('Open the browser again'));
    await t.tap(find.text('Cancel'));
    expect(taps.reopened, 1);
    expect(taps.cancelled, 1);
  });

  testWidgets('no role: the account, a message, Ask for access', (t) async {
    final taps = SignInTaps();
    await show(t, signIn(stage: .noRole, taps: taps));

    expect(find.byType(NoRolePanel), findsOneWidget);
    expect(find.text('olena.k@corp.example'), findsOneWidget);
    expect(
      find.text(
        'signed in with Microsoft Entra ID · groups: All-Staff, '
        'OT-Viewers-Lviv',
      ),
      findsOneWidget,
    );
    expect(find.text('You have no role on plant yet'), findsOneWidget);

    // The gateway takes 500 characters; the field holds no more.
    await t.enterText(find.byType(TextField), 'x' * 600);
    await t.tap(find.text('Ask for access'));
    expect(taps.asked.single, hasLength(NoRolePanel.maxMessage));
    await t.tap(find.text('Sign out'));
    expect(taps.signedOut, 1);
  });

  testWidgets('asked: the teal card with the time, and Sign out', (t) async {
    await show(t, signIn(stage: .asked));

    expect(find.text('Waiting for an administrator'), findsOneWidget);
    expect(find.text('✓ Asked at 05:22'), findsOneWidget);
    expect(find.byType(TextField), findsNothing);
    expect(find.text('Ask for access'), findsNothing);
    expect(find.text('Sign out'), findsOneWidget);
  });

  NoRoleData noRole(NoRoleStage stage, {String? by}) => NoRoleData(
    site: 'plant',
    account: 'olena.k',
    method: 'Microsoft Entra ID',
    groups: const IListConst([]),
    stage: stage,
    askedAt: DateTime(2026, 11, 28, 9, 5),
    sameDay: false,
    declinedBy: by,
  );

  testWidgets('declined: a grey card that names the administrator', (t) async {
    await show(t, signIn(noRole: noRole(.declined, by: 'taras')));

    expect(find.text('Declined by taras'), findsOneWidget);
    expect(find.text('Ask again'), findsNothing);
    expect(find.byType(TextField), findsNothing);
    expect(find.text('Sign out'), findsOneWidget);
  });

  testWidgets('a request of seven days can be made again', (t) async {
    final taps = SignInTaps();
    await show(t, signIn(noRole: noRole(.old), taps: taps));

    expect(find.textContaining('no answer in 7 days'), findsOneWidget);
    await t.tap(find.text('Ask again'));
    expect(taps.asked, ['']);
  });

  testWidgets('the welcome says which company sign-in it was and where '
      'the roles came from', (t) async {
    await show(t, signIn(stage: .welcome));

    expect(find.text('Welcome, olena.k'), findsOneWidget);
    expect(
      find.text('engineer from your groups in Microsoft Entra ID'),
      findsOneWidget,
    );
    expect(
      find.text('operator-line2 given by admin (no end)'),
      findsOneWidget,
    );
  });

  group('Welcome back of a company account', () {
    const entra = SsoMethodData(
      id: 'entra',
      label: 'Microsoft Entra ID',
      icon: AppIcon.markMicrosoft,
    );
    UnlockData unlock(
      UnlockForm form, {
      SsoMethodData? sso,
      String? via,
      SignedOutWhy? why,
      FallbackWhy? fallback,
      int? days,
    }) => UnlockData(
      form: form,
      fallback: fallback,
      method: UnlockMethod.touchId,
      os: DeviceOs.mac,
      site: 'plant',
      user: 'olena.k',
      host: 'plant.corp.example:8446',
      withStandby: false,
      down: false,
      passwordEveryDays: days,
      version: '1.0',
      signedOut: why,
      via: via,
      sso: sso,
    );

    testWidgets('the card says via which sign-in', (t) async {
      await show(
        t,
        signIn(
          unlock: unlock(
            UnlockForm.unlock,
            sso: entra,
            via: 'Microsoft Entra ID',
          ),
        ),
      );
      expect(find.text('via Microsoft Entra ID'), findsOneWidget);
      expect(
        find.text('Sign in with Microsoft Entra ID instead'),
        findsOneWidget,
      );
    });

    testWidgets('reauth_days of an OpenID Connect account: its button, no '
        'password', (t) async {
      final taps = SignInTaps();
      await show(
        t,
        signIn(
          taps: taps,
          unlock: unlock(
            UnlockForm.signedOut,
            sso: entra,
            via: 'Microsoft Entra ID',
            why: SignedOutWhy.passwordDue,
          ),
        ),
      );
      // a gateway older than reauth_days in /api/info: no number
      expect(
        find.text(
          'plant asks for a fresh sign-in with Microsoft Entra ID',
        ),
        findsOneWidget,
      );
      expect(find.textContaining(' days'), findsNothing);
      expect(find.text('Password for olena.k'), findsNothing);
      expect(find.byType(LogInButton), findsNothing);
      await t.tap(find.text('Continue with Microsoft Entra ID'));
      expect(taps.sso, ['entra']);
    });

    testWidgets('no notice of an OpenID Connect account asks for a password', (
      t,
    ) async {
      String? noticeOf(UnlockForm form, {SignedOutWhy? why}) {
        final w = <SignedOutWhy?, String>{
          null:
              'Sign in with Microsoft Entra ID. Touch ID stays on for the '
              'next time.',
          SignedOutWhy.removed:
              'An administrator removed this Mac from '
              'your devices. Sign in with Microsoft Entra ID; you can turn '
              'Touch ID on again after.',
          SignedOutWhy.devicesOff:
              'An administrator turned devices off on '
              'this gateway. Studio removed its key; sign in with Microsoft '
              'Entra ID.',
          SignedOutWhy.unknown:
              'The gateway has no record of this Mac any '
              'more. Sign in with Microsoft Entra ID; you can turn Touch ID '
              'on again after.',
        };
        return w[why];
      }

      for (final (form, why) in [
        (UnlockForm.fallback, null),
        (UnlockForm.signedOut, SignedOutWhy.removed),
        (UnlockForm.signedOut, SignedOutWhy.devicesOff),
        (UnlockForm.signedOut, SignedOutWhy.unknown),
      ]) {
        await show(
          t,
          signIn(
            unlock: unlock(
              form,
              sso: entra,
              via: 'Microsoft Entra ID',
              why: why,
              fallback: FallbackWhy.lockedOut,
            ),
          ),
        );
        expect(
          find.text(noticeOf(form, why: why)!),
          findsOneWidget,
          reason: '$why',
        );
        expect(find.textContaining('password'), findsNothing, reason: '$why');
      }
    });

    testWidgets('a directory account keeps the password, via its label', (
      t,
    ) async {
      await show(
        t,
        signIn(
          unlock: unlock(
            UnlockForm.signedOut,
            via: 'CORP',
            why: SignedOutWhy.passwordDue,
          ),
        ),
      );
      expect(find.text('password · via CORP'), findsOneWidget);
      // a gateway older than reauth_days in /api/info: no number
      expect(
        find.text('plant asks for a fresh sign-in with CORP'),
        findsOneWidget,
      );
      expect(find.textContaining(' days'), findsNothing);
      expect(find.byType(LogInButton), findsOneWidget);
      expect(find.byType(SsoButton), findsNothing);
    });

    testWidgets('password_due names the days of the method, when the '
        'gateway tells them (#269)', (t) async {
      await show(
        t,
        signIn(
          unlock: unlock(
            UnlockForm.signedOut,
            sso: entra,
            via: 'Microsoft Entra ID',
            why: SignedOutWhy.passwordDue,
            days: 7,
          ),
        ),
      );
      expect(
        find.text(
          'plant asks for a sign-in with Microsoft Entra ID every 7 days',
        ),
        findsOneWidget,
      );
      expect(
        find.text(
          'It was 7 days since the last sign-in with Microsoft Entra ID '
          'here. Touch ID works again after the sign-in.',
        ),
        findsOneWidget,
      );
      expect(find.textContaining('password'), findsNothing);

      await show(
        t,
        signIn(
          unlock: unlock(
            UnlockForm.signedOut,
            via: 'CORP',
            why: SignedOutWhy.passwordDue,
            days: 90,
          ),
        ),
      );
      expect(
        find.text('plant asks for a sign-in with CORP every 90 days'),
        findsOneWidget,
      );
      expect(
        find.text(
          'It was 90 days since the last sign-in with CORP here. Log in '
          'with the password; Touch ID works again after this login.',
        ),
        findsOneWidget,
      );
    });

    testWidgets('password_due of an account whose method is gone names '
        'neither a method nor days', (t) async {
      await show(
        t,
        signIn(
          unlock: unlock(
            UnlockForm.signedOut,
            why: SignedOutWhy.passwordDue,
          ),
        ),
      );
      expect(find.text('plant asks for a fresh sign-in'), findsOneWidget);
      expect(find.textContaining(' days'), findsNothing);
    });
  });

  group('the device-key offer says how often the account signs in again '
      '(#269)', () {
    OfferData offer({String? via, int? days}) => OfferData(
      method: UnlockMethod.touchId,
      os: DeviceOs.mac,
      biometric: true,
      site: 'plant',
      user: 'olena.k',
      role: 'engineer',
      maxPerUser: 5,
      passwordEveryDays: days,
      via: via,
    );

    testWidgets('a local account: the password, the policy days', (t) async {
      await show(t, signIn(offer: offer(days: 30)));
      expect(
        find.text('plant asks for the password once every 30 days.'),
        findsOneWidget,
      );
    });

    testWidgets('a company account: its method and its days', (t) async {
      await show(t, signIn(offer: offer(via: 'Microsoft Entra ID', days: 7)));
      expect(
        find.text(
          'plant asks for a sign-in with Microsoft Entra ID once every 7 '
          'days.',
        ),
        findsOneWidget,
      );
      expect(find.textContaining('password once'), findsNothing);
    });

    testWidgets('a company account on an older gateway: no number', (t) async {
      await show(t, signIn(offer: offer(via: 'CORP')));
      expect(
        find.text(
          'plant asks for a fresh sign-in with CORP from time to time.',
        ),
        findsOneWidget,
      );
      expect(find.textContaining(' days'), findsNothing);
    });
  });

  testWidgets('a method of a kind this Studio does not know is named as '
      'not usable here, with the ways that are (#269)', (t) async {
    await show(
      t,
      signIn(
        localOpen: true,
        data: SignInData(
          site: 'plant',
          sso: const IListConst([]),
          directories: const IListConst([]),
          local: LocalAccounts.adminsOnly,
          localOpen: true,
          newer: const ['Passkeys'].lock,
        ),
      ),
    );
    expect(
      find.text('Passkeys needs a newer WYRM Studio.'),
      findsOneWidget,
    );
    expect(find.text('Continue with Passkeys'), findsNothing);
    expect(find.byType(LogInButton), findsOneWidget);
  });
}
