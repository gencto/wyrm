import 'package:app/common/app_store.dart';
import 'package:app/navigation/app_router.dart';
import 'package:async_redux/async_redux.dart';
import 'package:auto_route/auto_route.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/device/actions/lock_action.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/unlock_stage.dart';
import 'package:ui/buttons/log_in_button.dart';
import 'package:ui/buttons/sso_button.dart';
import 'package:ui/containers/no_role_panel.dart';
import 'package:ui/containers/sso_waiting_card.dart';
import 'package:ui/inputs/boxed_form_field.dart';
import 'package:ui/theme/common.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/log_in_app.dart';

/// A session nobody on the page asked for at that moment takes the page
/// into Studio (company-signin.md §1): the browser came back from the
/// company sign-in, and an administrator gave the waiting account a role.
/// Through the app's own router; one test, because the router is built
/// once per file.
void main() {
  setUpAll(loadFonts);

  testWidgets('the browser returns: Studio; no role, a role given: Studio', (
    t,
  ) async {
    await S.load(const Locale('en'));
    t.view.physicalSize = const Size(1440, 1000);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final app =
        LogInApp(
          info: const GatewayInfo(
            site: 'plant',
            version: '0.1.0',
            tls: true,
            devices: DevicePolicy(enabled: true),
            signIn: [
              SignInOption(
                id: 'entra',
                kind: SourceKind.oidc,
                label: 'Microsoft Entra ID',
                icon: SignInIcon.microsoft,
              ),
              SignInOption(
                id: 'corp',
                kind: SourceKind.ldap,
                label: 'CORP',
                icon: SignInIcon.directory,
              ),
            ],
            local: LocalAccess.adminsOnly,
          ),
        )..put(
          (a) => a.copyWith.login(gateway: gw, user: user, password: password),
        );
    final store = app.store;
    createAppRouter(store);
    await t.pumpWidget(
      StoreProvider<AppState>(
        store: store,
        child: AppStore(
          store: store,
          child: MaterialApp.router(
            routerConfig: appRouter.config(
              reevaluateListenable: ReevaluateListenable.stream(
                store.onChange
                    .map((s) => SelectSession(s).isAvailable)
                    .distinct()
                    .where((available) => !available),
              ),
            ),
            theme: darkTheme(),
            localizationsDelegates: const [
              S.delegate,
              ...GlobalMaterialLocalizations.delegates,
            ],
          ),
        ),
      ),
    );
    await app.settle(t);
    String route() => appRouter.topRoute.name;
    bool inStudio() => appRouter.stack.any((r) => r.name == StudioRoute.name);
    Future<void> press(Finder what) async {
      await t.pump(const Duration(seconds: 2));
      await t.tap(what.hitTestable().last);
      await app.settle(t);
    }

    Future<void> lockAndLogOut() async {
      store.dispatchSync(LockAction());
      await app.settle(t);
      await t.tap(find.text('Log out'));
      await app.settle(t);
      expect(store.state.session.token, isNull);
      expect(route(), LogInRoute.name);
    }

    expect(route(), LogInRoute.name);

    // 1. The company button, the browser, its return: the offer of a
    // device key as after a password (Not now), the welcome, then Studio.
    await press(find.byType(SsoButton));
    expect(find.byType(SsoWaitingCard), findsOneWidget);
    expect(route(), LogInRoute.name);
    await t.runAsync(() async => app.ssoReturn.comeBack('a1'));
    await app.settle(t);
    expect(app.login.ssoOpened?.attempt, 'a1');
    expect(store.state.session.token, isNotNull);
    expect(store.state.device.stage, UnlockStage.offer);
    expect(route(), LogInRoute.name, reason: 'the offer waits');
    await t.tap(find.text('Not now'));
    await app.settleWelcome(t);
    expect(inStudio(), isTrue, reason: route());
    await lockAndLogOut();

    // 2. A password of an account without a role: the page stays, asks,
    // and goes in when an administrator gives the role.
    final roleless = FakeRoleless(full: app.login.session);
    app.login.roleless = roleless;
    await t.enterText(
      find
          .descendant(
            of: find.byWidgetPredicate(
              (w) => w is BoxedFormField && w.label == 'Password',
            ),
            matching: find.byType(EditableText),
          )
          .hitTestable(),
      password,
    );
    await press(find.byType(LogInButton));
    expect(find.byType(NoRolePanel), findsOneWidget);
    expect(route(), LogInRoute.name);
    await press(find.text('Ask for access'));
    expect(roleless.asked, hasLength(1));
    await t.runAsync(
      () async => roleless.answer(
        const AccessAsk(state: AccessAskState.given, roles: ['engineer']),
      ),
    );
    await app.settleWelcome(t);
    expect(roleless.entered, isTrue);
    expect(store.state.session.noRole, isFalse);
    expect(inStudio(), isTrue, reason: route());

    // The preload's own waits (5 s each) run out.
    await t.pumpWidget(const SizedBox());
    await t.pump(const Duration(seconds: 6));
    await app.settle(t);
  });
}
