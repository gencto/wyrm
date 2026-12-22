import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/sso.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/login_failure.dart';
import 'package:ui/buttons/log_in_button.dart';
import 'package:ui/buttons/sso_button.dart';
import 'package:ui/containers/no_role_panel.dart';
import 'package:ui/containers/sso_waiting_card.dart';
import 'package:ui/inputs/kind_switch_form_field.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/log_in_app.dart';

/// The log-in page of a gateway with company sign-in (company-signin.md
/// §1, ADR 0060) through its connector: what `/api/info` builds, and what
/// each control does — read from the store, the fake gateway, the browser
/// and the return channel, never from which actions ran. The steps that
/// leave for Studio are in `sign_in_flow_test.dart`, with the router.
///
/// Before a log-in the page names the gateway by its host (`plant:8446`),
/// as its status line does.
void main() {
  setUpAll(loadFonts);

  setUp(() => S.load(const Locale('en')));

  const oidc = SignInOption(
    id: 'entra',
    kind: SourceKind.oidc,
    label: 'Microsoft Entra ID',
    icon: SignInIcon.microsoft,
  );
  const ldap = SignInOption(
    id: 'corp',
    kind: SourceKind.ldap,
    label: 'CORP',
    icon: SignInIcon.directory,
  );

  GatewayInfo info(List<SignInOption> signIn, LocalAccess local) => GatewayInfo(
    site: 'plant',
    version: '0.1.0',
    tls: true,
    devices: const DevicePolicy(enabled: true),
    signIn: signIn,
    local: local,
  );

  WyrmException refusal(
    String code, {
    Map<String, Object?> extra = const {},
  }) => WyrmException.fromError(
    Value.from({
      'status': Status.permissionDenied.code,
      'message': code,
      'code': code,
      ...extra,
    }),
  );

  AppState form(AppState a) =>
      a.copyWith.login(gateway: gw, user: user, password: password);

  LogInApp appWith(
    List<SignInOption> signIn, [
    LocalAccess local = LocalAccess.adminsOnly,
  ]) => LogInApp(info: info(signIn, local))..put(form);

  Future<void> press(WidgetTester t, LogInApp app, Finder what) async {
    // The form has risen into place.
    await t.pump(const Duration(seconds: 2));
    await t.tap(what.hitTestable());
    await app.settle(t);
  }

  testWidgets('a gateway without company sign-in keeps the plain form', (
    t,
  ) async {
    final app = appWith(const [], LocalAccess.on);
    await app.pumpLogIn(t);

    expect(find.byType(SsoButton), findsNothing);
    expect(find.byType(KindSwitchFormField), findsNothing);
    expect(find.text('User'), findsOneWidget);
    expect(t.widget<LogInButton>(find.byType(LogInButton)).outlined, isFalse);
  });

  testWidgets('the form is built from /api/info; the switch names the '
      'method of the log-in', (t) async {
    final app = appWith(const [oidc, ldap]);
    await app.pumpLogIn(t);

    expect(find.text('Continue with Microsoft Entra ID'), findsOneWidget);
    expect(find.text('or with a password'), findsOneWidget);
    expect(find.text('CORP user'), findsOneWidget);
    expect(
      find.textContaining(
        'sign-in: Microsoft Entra ID, CORP directory, local administrators',
      ),
      findsOneWidget,
    );
    expect(t.widget<LogInButton>(find.byType(LogInButton)).outlined, isTrue);

    await press(t, app, find.text('Local administrator'));
    expect(app.store.state.login.method, localMethod);
    expect(find.text('Local user'), findsOneWidget);

    await press(t, app, find.text('CORP directory'));
    expect(app.store.state.login.method, 'corp');

    // The directory did not answer: the notice, and the password was
    // sent with the directory's id.
    app.login.error = refusal(
      'directory_unreachable',
      extra: {'label': 'CORP', 'timeout_s': 5},
    );
    await press(t, app, find.byType(LogInButton));
    expect(app.login.method, 'corp');
    expect(
      app.store.state.login.failure,
      LoginFailure.directoryUnreachable,
    );
    expect(find.text('The CORP directory does not answer'), findsOneWidget);
    expect(
      find.textContaining('plant:8446 could not reach the directory in 5 s.'),
      findsOneWidget,
    );
    expect(find.byType(KindSwitchFormField), findsOneWidget);
    expect(t.widget<LogInButton>(find.byType(LogInButton)).outlined, isFalse);

    // The other kind: the notice of the directory goes.
    await press(t, app, find.text('Local administrator'));
    expect(find.text('The CORP directory does not answer'), findsNothing);

    app.login.error = refusal('local_not_allowed');
    await press(t, app, find.byType(LogInButton));
    expect(app.login.method, localMethod);
    expect(
      find.text(
        'Only administrators of plant:8446 log in with a local account '
        'here. '
        'Use Microsoft Entra ID or CORP directory.',
      ),
      findsOneWidget,
    );
    expect(find.byType(AlertDialog), findsNothing);
  });

  testWidgets('OIDC only: the link opens the form for local accounts', (
    t,
  ) async {
    final app = appWith(const [oidc]);
    await app.pumpLogIn(t);

    expect(t.widget<SsoButton>(find.byType(SsoButton)).vm.tall, isTrue);
    expect(find.byType(LogInButton), findsNothing);

    await press(t, app, find.text('Local administrator account'));
    expect(find.byType(LogInButton), findsOneWidget);
    expect(find.text('Local user'), findsOneWidget);
    expect(find.text('Local administrator account'), findsNothing);
    expect(t.widget<LogInButton>(find.byType(LogInButton)).outlined, isFalse);
  });

  testWidgets('local: off has no local tab and no link', (t) async {
    final app = appWith(const [oidc], LocalAccess.off);
    await app.pumpLogIn(t);

    expect(find.text('Local administrator account'), findsNothing);
    expect(find.text('Local account'), findsNothing);
    expect(find.byType(LogInButton), findsNothing);
  });

  testWidgets('a local mode of a newer gateway: the local form is offered '
      'and nothing is said of administrators (#269)', (t) async {
    final app = appWith(const [oidc], LocalAccess.unknown);
    await app.pumpLogIn(t);

    expect(find.byType(SsoButton), findsOneWidget);
    expect(find.textContaining('dministrator'), findsNothing);
    await press(t, app, find.text('Local account'));
    expect(find.byType(LogInButton), findsOneWidget);

    // the gateway keeps its rule, and the page says it
    app.login.error = refusal('local_not_allowed');
    await press(t, app, find.byType(LogInButton));
    expect(app.store.state.login.failure, LoginFailure.localNotAllowed);
    expect(app.store.state.session.token, isNull);
  });

  testWidgets('the company button opens the browser and waits; Open the '
      'browser again; Cancel', (t) async {
    final app = appWith(const [oidc, ldap]);
    await app.pumpLogIn(t);

    await press(t, app, find.byType(SsoButton));
    expect(app.login.ssoStarted?.id, 'entra');
    expect(app.web.opened, hasLength(1));
    expect(app.ssoReturn.listening, isTrue);
    expect(find.byType(SsoWaitingCard), findsOneWidget);
    expect(find.byType(LogInButton), findsNothing);
    expect(
      find.textContaining('Waiting for Microsoft Entra ID'),
      findsOneWidget,
    );

    await press(t, app, find.text('Open the browser again'));
    expect(app.web.opened, hasLength(2));
    expect(app.web.opened.last, app.web.opened.first);

    await press(t, app, find.text('Cancel'));
    expect(find.byType(SsoWaitingCard), findsNothing);
    expect(app.ssoReturn.listening, isFalse);
    expect(find.byType(SsoButton), findsOneWidget);
    expect(app.store.state.session.token, isNull);
  });

  testWidgets('idp_unreachable: the button is off with its line, and Log '
      'in becomes the main way', (t) async {
    final app = appWith(const [oidc, ldap]);
    app.login.ssoStartFails = refusal('idp_unreachable');
    await app.pumpLogIn(t);

    await press(t, app, find.byType(SsoButton));
    expect(app.store.state.ssoAttempt.failure, LoginFailure.idpUnreachable);
    expect(find.byType(SsoWaitingCard), findsNothing);
    expect(t.widget<SsoButton>(find.byType(SsoButton)).vm.down, isTrue);
    expect(
      find.text(
        'plant:8446 cannot reach Microsoft Entra ID. Use your CORP password '
        'below or a local administrator account.',
      ),
      findsOneWidget,
    );
    expect(t.widget<LogInButton>(find.byType(LogInButton)).outlined, isFalse);
    expect(find.byType(AlertDialog), findsNothing, reason: 'the page says it');
    expect(app.web.opened, isEmpty);
  });

  testWidgets('no role: the account card, Ask for access, the asked card, '
      'a decline, Sign out', (t) async {
    final roleless = FakeRoleless(
      groups: const ['All-Staff', 'OT-Viewers-Lviv'],
    );
    final app = appWith(const [oidc, ldap]);
    app.login.roleless = roleless;
    await app.pumpLogIn(t);

    await press(t, app, find.byType(LogInButton));
    expect(app.store.state.session.noRole, isTrue);
    expect(app.store.state.session.token, isNull);
    expect(find.byType(NoRolePanel), findsOneWidget);
    expect(find.text('You have no role on plant:8446 yet'), findsOneWidget);
    expect(
      find.text('signed in with CORP · groups: All-Staff, OT-Viewers-Lviv'),
      findsOneWidget,
    );

    await t.enterText(find.byType(TextField), 'Commissioning line 2.');
    await press(t, app, find.text('Ask for access'));
    expect(roleless.asked, ['Commissioning line 2.']);
    expect(find.text('Waiting for an administrator'), findsOneWidget);
    expect(find.byType(TextField), findsNothing);
    expect(find.text('Ask for access'), findsNothing);

    await t.runAsync(() async {
      roleless.answer(
        AccessAsk(
          state: AccessAskState.declined,
          request: AccessRequest(
            id: 'r1',
            user: 'olena',
            at: DateTime(2026, 12, 7, 5, 22).millisecondsSinceEpoch ~/ 1000,
            state: AccessRequestState.declined,
            answeredBy: 'taras',
          ),
        ),
      );
    });
    await app.settle(t);
    expect(find.text('Declined by taras'), findsOneWidget);
    expect(find.text('Ask again'), findsNothing);

    await press(t, app, find.text('Sign out'));
    expect(app.store.state.session.noRole, isFalse);
    expect(roleless.closed, isTrue);
    expect(find.byType(NoRolePanel), findsNothing);
    expect(find.byType(LogInButton), findsOneWidget);
  });

  testWidgets('a request of seven days shows Ask again', (t) async {
    final roleless = FakeRoleless()
      ..now = const AccessAsk(
        state: AccessAskState.open,
        request: AccessRequest(
          id: 'r1',
          user: 'olena',
          at: 1,
          state: AccessRequestState.open,
        ),
      );
    final app = appWith(const [ldap]);
    app.login.roleless = roleless;
    await app.pumpLogIn(t);
    await press(t, app, find.byType(LogInButton));
    // The page's clock: a second later the request is years old.
    await t.pump(const Duration(seconds: 2));
    await app.settle(t);

    expect(find.textContaining('no answer in 7 days'), findsOneWidget);
    await press(t, app, find.text('Ask again'));
    expect(roleless.asked, ['']);
  });
}
