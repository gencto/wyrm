import 'dart:async';
import 'dart:io';

import 'package:async_redux/async_redux.dart';
import 'package:business/persistor.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/device/actions/load_device_action.dart';
import 'package:business/redux/device/actions/lock_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/probe_gateway_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_method_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/services/sso_return/sso_return.dart';
import 'package:business/redux/session/actions/ask_access_action.dart';
import 'package:business/redux/session/actions/leave_no_role_action.dart';
import 'package:business/redux/session/actions/log_out_action.dart';
import 'package:business/redux/sign_in_admin/actions/answer_access_request_action.dart';
import 'package:business/redux/sign_in_admin/actions/check_person_action.dart';
import 'package:business/redux/sign_in_admin/actions/load_sign_in_methods_action.dart';
import 'package:business/redux/sign_in_admin/actions/open_person_action.dart';
import 'package:business/redux/sign_in_admin/actions/retrieve_access_requests_action.dart';
import 'package:business/redux/sign_in_admin/actions/save_sign_in_method_action.dart';
import 'package:business/redux/sign_in_admin/actions/select_sign_in_method_action.dart';
import 'package:business/redux/sign_in_admin/actions/set_hand_role_action.dart';
import 'package:business/redux/sign_in_admin/actions/set_local_mode_action.dart';
import 'package:business/redux/sign_in_admin/actions/sign_out_person_action.dart';
import 'package:business/redux/sign_in_admin/actions/test_sign_in_method_action.dart';
import 'package:business/redux/site/actions/view_site_action.dart';
import 'package:business/redux/sso_attempt/actions/cancel_sso_action.dart';
import 'package:business/redux/sso_attempt/actions/finish_sso_action.dart';
import 'package:business/redux/sso_attempt/actions/open_sso_again_action.dart';
import 'package:business/redux/sso_attempt/actions/start_sso_action.dart';
import 'package:business/redux/sso_attempt/models/sso_attempt_state.dart';
import 'package:business/redux/system/actions/show_system_action.dart';
import 'package:business/wyrm/device_keys.dart';
import 'package:business/wyrm/sign_in.dart';
import 'package:business/wyrm/sso.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/access_tab.dart';
import 'package:models/attention_item.dart';
import 'package:models/login_failure.dart';
import 'package:models/sign_in_mark.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:models/sso_step.dart';
import 'package:models/unlock_stage.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// The selectors over a state.
class _Read with Selectors, WaitingGiven {
  _Read(this.state);

  @override
  final AppState state;

  @override
  Waiting get given => const Waiting.none();
}

/// Company sign-in (ADR 0060, docs/design/specs/company-signin.md): the
/// methods of `/api/info`, the password log-in with its method and typed
/// refusals, the browser sign-in and its return, the account without a
/// role, and Access › Sign-in.
void main() {
  const gw = 'http://a:8445';

  GatewayInfo infoWith(List<SignInOption> signIn, [LocalAccess? local]) =>
      GatewayInfo(
        site: 'plant',
        version: '0.1.0',
        tls: false,
        devices: const DevicePolicy(enabled: true),
        signIn: signIn,
        local: local ?? LocalAccess.on,
      );

  const oidc = SignInOption(
    id: 'entra',
    kind: SourceKind.oidc,
    label: 'Microsoft',
    icon: SignInIcon.microsoft,
  );
  const ldap = SignInOption(
    id: 'ad',
    kind: SourceKind.ldap,
    label: 'Plant directory',
    icon: SignInIcon.directory,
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

  Future<void> fill(Store<AppState> s) async {
    await s.dispatchAndWait(SetGatewayAction(gw));
    await s.dispatchAndWait(SetUserAction('olena'));
    await s.dispatchAndWait(SetPasswordAction('pw-1'));
  }

  /// Lets timers (the watch's first read) and their microtasks run.
  Future<void> settle() async {
    for (var i = 0; i < 5; i++) {
      await Future<void>.delayed(Duration.zero);
    }
  }

  group('the methods of the gateway', () {
    test('a probe reads sign_in and local of /api/info', () async {
      final login = FakeLogin()
        ..info_ = infoWith([oidc, ldap], LocalAccess.adminsOnly);
      final s = fakeStore(login: login);
      await s.dispatchAndWait(SetGatewayAction(gw));

      await s.dispatchAndWait(ProbeGatewayAction());

      final methods = s.state.session.signInMethods;
      expect(methods.map((m) => m.id), ['entra', 'ad']);
      expect(methods[0].kind, SignInMethodKind.oidc);
      expect(methods[0].mark, SignInMark.microsoft);
      expect(methods[1].kind, SignInMethodKind.ldap);
      expect(methods[1].label, 'Plant directory');
      expect(s.state.session.localMode, LocalAccess.adminsOnly);
    });

    test('a gateway without /api/info offers none', () async {
      final login = FakeLogin()..info_ = infoWith([oidc]);
      final s = fakeStore(login: login);
      await s.dispatchAndWait(SetGatewayAction(gw));
      await s.dispatchAndWait(ProbeGatewayAction());
      expect(s.state.session.signInMethods, hasLength(1));

      login.info_ = null;
      await s.dispatchAndWait(ProbeGatewayAction());

      expect(s.state.session.signInMethods, isEmpty);
      expect(s.state.session.localMode, LocalAccess.on);
    });

    test('a kind of a newer gateway is a method this Studio cannot use, '
        'never a failed probe', () async {
      const later = SignInOption(
        id: 'pass',
        kind: SourceKind.unknown,
        label: 'Passkeys',
      );
      final login = FakeLogin()..info_ = infoWith([later, ldap]);
      final s = fakeStore(login: login);
      await s.dispatchAndWait(SetGatewayAction(gw));

      await s.dispatchAndWait(ProbeGatewayAction());

      final methods = s.state.session.signInMethods;
      expect(methods.map((m) => m.kind), [
        SignInMethodKind.unknown,
        SignInMethodKind.ldap,
      ]);
      // nothing takes it for a directory of the form
      expect(signInKindOf(s.state), 'ad');
    });

    test('the days between full sign-ins: of the method for a company '
        'account, of the policy for a local one, none when not told', () {
      AppState of(List<SignInOption> signIn) {
        final initial = AppState.initial();
        return initial.copyWith(
          device: initial.device.copyWith(
            policy: const DevicePolicy(enabled: true, passwordEveryDays: 45),
          ),
          session: initial.session.copyWith(
            signInMethods: signIn.map(signInMethodOf).toIList(),
          ),
        );
      }

      final told = _Read(
        of([oidc.copyWith(reauthDays: 7), ldap.copyWith(reauthDays: 90)]),
      );
      expect(told.fullSignInEveryDays(null), 45);
      expect(told.fullSignInEveryDays(localMethod), 45);
      expect(told.fullSignInEveryDays('entra'), 7);
      expect(told.fullSignInEveryDays('ad'), 90);
      // a method the gateway no longer offers: its days are not known
      expect(told.fullSignInEveryDays('gone'), isNull);
      // a gateway older than `reauth_days`: never the local accounts' 45
      expect(_Read(of([oidc])).fullSignInEveryDays('entra'), isNull);
      // no policy read yet: the gateway's default
      expect(_Read(AppState.initial()).fullSignInEveryDays(null), 30);
    });

    test('they stay after a log out', () async {
      final login = FakeLogin()..info_ = infoWith([ldap]);
      final s = fakeStore(login: login);
      await fill(s);
      await s.dispatchAndWait(ProbeGatewayAction());
      await s.dispatchAndWait(LogInAction());
      expect(s.state.session.token, isNotNull);
      expect(s.state.session.signInMethods, hasLength(1));

      await s.dispatchAndWait(LogOutAction());

      expect(s.state.session.token, isNull);
      expect(s.state.session.signInMethods, hasLength(1));
      expect(s.state.session.lastKind[gw], 'ad');
    });
  });

  group('the password log-in', () {
    test('names no method on a gateway without company sign-in', () async {
      final login = FakeLogin();
      final s = fakeStore(login: login);
      await fill(s);

      await s.dispatchAndWait(LogInAction());

      expect(login.method, isNull);
      expect(s.state.session.lastKind[gw], localMethod);
    });

    test('names the switch choice, and remembers it per gateway', () async {
      final login = FakeLogin()..info_ = infoWith([ldap]);
      final s = fakeStore(login: login);
      await fill(s);
      await s.dispatchAndWait(ProbeGatewayAction());

      // Nothing chosen and nothing remembered: the directory.
      expect(signInMethodFor(LogInAction()..setStore(s)), 'ad');

      await s.dispatchAndWait(SetMethodAction(localMethod));
      expect(signInMethodFor(LogInAction()..setStore(s)), localMethod);

      await s.dispatchAndWait(SetMethodAction('ad'));
      await s.dispatchAndWait(LogInAction());
      expect(login.method, 'ad');
      expect(s.state.session.lastKind[gw], 'ad');

      // The next log-in on this gateway starts from the kind used last.
      await s.dispatchAndWait(LogOutAction());
      await s.dispatchAndWait(SetMethodAction(null));
      await s.dispatchAndWait(SetPasswordAction('pw-1'));
      await s.dispatchAndWait(LogInAction());
      expect(login.method, 'ad');
    });

    test('a method the gateway no longer offers is not named', () async {
      final login = FakeLogin()..info_ = infoWith([ldap]);
      final s = fakeStore(login: login);
      await fill(s);
      await s.dispatchAndWait(ProbeGatewayAction());
      await s.dispatchAndWait(SetMethodAction('gone'));

      await s.dispatchAndWait(LogInAction());

      expect(login.method, 'ad');
    });

    final typed = {
      'local_not_allowed': LoginFailure.localNotAllowed,
      'directory_unreachable': LoginFailure.directoryUnreachable,
      'idp_unreachable': LoginFailure.idpUnreachable,
      'account_disabled': LoginFailure.accountDisabled,
      'name_clash': LoginFailure.nameClash,
      'sso_cancelled': LoginFailure.ssoCancelled,
      'sso_refused': LoginFailure.ssoRefused,
    };
    for (final MapEntry(key: code, value: failure) in typed.entries) {
      test('$code is the typed failure $failure', () async {
        final s = fakeStore(login: FakeLogin(error: refusal(code)));
        await fill(s);

        final status = await s.dispatchAndWait(LogInAction());

        expect(status.isCompletedFailed, isTrue);
        expect(s.state.login.failure, failure);
        expect(s.state.session.token, isNull);
      });
    }

    test('directory_unreachable carries the label, hosts and time', () async {
      final e = refusal(
        'directory_unreachable',
        extra: {
          'label': 'Plant directory',
          'hosts': ['dc1.plant', 'dc2.plant'],
          'timeout_s': 5,
        },
      );
      final s = fakeStore(login: FakeLogin(error: e));
      await fill(s);

      await s.dispatchAndWait(LogInAction());

      final facts = s.state.login.refusal!;
      expect(facts.label, 'Plant directory');
      expect(facts.hosts, ['dc1.plant', 'dc2.plant']);
      expect(facts.timeoutS, 5);

      // The other choice of the switch starts clean.
      await s.dispatchAndWait(SetMethodAction(localMethod));
      expect(s.state.login.failure, isNull);
      expect(s.state.login.refusal, isNull);
    });

    test('a wrong password stays the plain failure, with no facts', () async {
      final e = WyrmException.of(Status.permissionDenied, 'no');
      final s = fakeStore(login: FakeLogin(error: e));
      await fill(s);

      await s.dispatchAndWait(LogInAction());

      expect(s.state.login.failure, LoginFailure.wrong);
      expect(s.state.login.refusal, isNull);
    });
  });

  group('the browser sign-in', () {
    late FakeLogin login;
    late FakeWebBrowser browser;
    late FakeSsoReturn back;
    late Store<AppState> s;

    setUp(() async {
      login = FakeLogin()..info_ = infoWith([oidc]);
      browser = FakeWebBrowser();
      back = FakeSsoReturn();
      s = fakeStore(
        login: login,
        webBrowser: browser,
        ssoReturn: back,
        newPkce: () => SsoPkce.of('v' * 43),
      );
      await s.dispatchAndWait(SetGatewayAction(gw));
    });

    test('PKCE: the challenge is the S256 of the verifier', () {
      // RFC 7636 appendix B.
      final p = SsoPkce.of('dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk');
      expect(p.challenge, 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM');
      final a = SsoPkce.random();
      final b = SsoPkce.random();
      expect(a.verifier, hasLength(43));
      expect(a.challenge, hasLength(43));
      expect(a.verifier, isNot(b.verifier));
    });

    test('starts: challenge sent, browser opened, waiting', () async {
      final steps = <SsoStep?>[];
      s.onChange.listen((st) {
        if (steps.isEmpty || steps.last != st.ssoAttempt.step) {
          steps.add(st.ssoAttempt.step);
        }
      });

      await s.dispatchAndWait(StartSsoAction('entra'));
      await settle();

      expect(login.ssoStarted!.id, 'entra');
      expect(
        login.ssoStarted!.returnTo.toString(),
        'http://127.0.0.1:49152/sso',
      );
      expect(login.ssoStarted!.challenge, SsoPkce.of('v' * 43).challenge);
      expect(browser.opened.single.host, 'idp.example');
      expect(
        steps,
        containsAllInOrder([SsoStep.browserOpened, SsoStep.waitingForIdp]),
      );
      final a = s.state.ssoAttempt;
      expect(a.attempt, 'a1');
      expect(a.methodId, 'entra');
      expect(a.url, startsWith('https://idp.example/'));
      expect(back.listening, isTrue);

      await s.dispatchAndWait(OpenSsoAgainAction());
      expect(browser.opened, hasLength(2));
    });

    test('the verifier is never in the state', () async {
      await s.dispatchAndWait(StartSsoAction('entra'));
      expect('${s.state}', isNot(contains('v' * 43)));
    });

    test('the return is exchanged and Studio goes in', () async {
      await s.dispatchAndWait(StartSsoAction('entra'));

      back.comeBack('a1', 'code-1');
      await s.waitCondition((st) => st.session.token != null);

      expect(login.ssoOpened, (
        attempt: 'a1',
        code: 'code-1',
        verifier: 'v' * 43,
      ));
      expect(s.state.session.token, 'user:admin');
      expect(s.state.site.name, 'central');
      expect(s.state.ssoAttempt, const SsoAttemptState());
      expect(s.state.session.lastKind[gw], 'entra');
      expect(s.state.login.recent, [gw]);
      expect(back.listening, isFalse);
    });

    test('after the return the device key is offered, as after a password '
        'log-in', () async {
      await s.dispatchAndWait(StartSsoAction('entra'));

      await s.dispatchAndWait(
        FinishSsoAction(const SsoReturned(attempt: 'a1', code: 'code-1')),
      );

      // the field's user is the account the gateway named
      expect(s.state.login.user, 'admin');
      expect(s.state.session.token, 'user:admin');
      expect(s.state.device.stage, UnlockStage.offer);
    });

    test('a log-in names the device key of the account here, and the key '
        'remembers the method', () async {
      final settings = InMemoryKeyValueStorage();
      final records = DeviceRecords(settings);
      final origin = accountOf(gw, 'admin')!.origin;
      await records.write(
        origin,
        'admin',
        const DeviceRecord(site: 'central', deviceId: 'd1', alias: 'k1'),
      );
      // the account of Entra, as `/api/me` names its source
      login = FakeLogin(
        session: FakeSession(
          who: identityOf(
            subject: 'user:admin',
            site: 'central',
            roles: const ['admin'],
            max: 'config',
          ).copyWith(source: 'entra'),
        ),
      )..info_ = infoWith([oidc]);
      s = fakeStore(
        login: login,
        webBrowser: browser,
        ssoReturn: back,
        settings: settings,
        newPkce: () => SsoPkce.of('v' * 43),
      );
      await s.dispatchAndWait(SetGatewayAction(gw));
      await s.dispatchAndWait(SetUserAction('admin'));
      await s.dispatchAndWait(LoadDeviceAction());

      await s.dispatchAndWait(StartSsoAction('entra'));
      // the gateway counts this sign-in for `reauth_days` of the key
      expect(login.ssoStarted!.device, 'd1');

      await s.dispatchAndWait(
        FinishSsoAction(const SsoReturned(attempt: 'a1', code: 'code-1')),
      );
      expect((await records.read(origin, 'admin')).method, 'entra');
      expect(s.state.device.keyMethod, 'entra');
      expect(s.state.device.stage, UnlockStage.none, reason: 'a key is here');
    });

    test('a field without a key here names no device', () async {
      await s.dispatchAndWait(SetUserAction('olena'));
      await s.dispatchAndWait(StartSsoAction('entra'));
      expect(login.ssoStarted!.device, isNull);
    });

    test('a return of another attempt is ignored', () async {
      await s.dispatchAndWait(StartSsoAction('entra'));

      await s.dispatchAndWait(
        FinishSsoAction(const SsoReturned(attempt: 'other', code: 'c')),
      );

      expect(login.ssoOpened, isNull);
      expect(s.state.ssoAttempt.step, SsoStep.waitingForIdp);
    });

    test('a late return after Cancel is ignored', () async {
      await s.dispatchAndWait(StartSsoAction('entra'));
      await s.dispatchAndWait(CancelSsoAction());
      expect(s.state.ssoAttempt, const SsoAttemptState());
      expect(back.listening, isFalse);

      // The channel is closed; a return that still reaches the action
      // (a link the OS delivered late) changes nothing either.
      back.comeBack('a1');
      await s.dispatchAndWait(
        FinishSsoAction(const SsoReturned(attempt: 'a1', code: 'c1')),
      );

      expect(login.ssoOpened, isNull);
      expect(s.state.session.token, isNull);
      expect(s.state.ssoAttempt, const SsoAttemptState());
    });

    test('Cancel while the exchange runs drops its session', () async {
      login.ssoOpenHold = Completer<void>();
      await s.dispatchAndWait(StartSsoAction('entra'));
      back.comeBack('a1');
      await s.waitCondition((st) => st.ssoAttempt.step == SsoStep.session);

      await s.dispatchAndWait(CancelSsoAction());
      login.ssoOpenHold!.complete();
      await s.waitAllActions([]);

      expect(s.state.session.token, isNull);
      expect(login.session.closed, isTrue);
      expect(s.state.ssoAttempt, const SsoAttemptState());
    });

    test('idp_unreachable at the start is typed, with the host', () async {
      login.ssoStartFails = refusal(
        'idp_unreachable',
        extra: {'label': 'Microsoft', 'host': 'login.example'},
      );

      final status = await s.dispatchAndWait(StartSsoAction('entra'));

      expect(status.isCompletedFailed, isTrue);
      final a = s.state.ssoAttempt;
      expect(a.failure, LoginFailure.idpUnreachable);
      expect(a.facts!.hosts, ['login.example']);
      expect(a.methodId, 'entra');
      expect(a.step, isNull);
      expect(browser.opened, isEmpty);
      expect(back.listening, isFalse);
    });

    test('sso_cancelled at the exchange is typed', () async {
      login.ssoOpenFails = refusal('sso_cancelled');
      await s.dispatchAndWait(StartSsoAction('entra'));

      final status = await s.dispatchAndWait(
        FinishSsoAction(const SsoReturned(attempt: 'a1', code: 'c1')),
      );

      expect(status.isCompletedFailed, isTrue);
      expect(s.state.ssoAttempt.failure, LoginFailure.ssoCancelled);
      expect(s.state.session.token, isNull);

      // Cancel (or a new start) clears it.
      await s.dispatchAndWait(CancelSsoAction());
      expect(s.state.ssoAttempt.failure, isNull);
    });

    test('a gateway that does not answer is unreachable', () async {
      login.ssoStartFails = const SocketException('no route');

      await s.dispatchAndWait(StartSsoAction('entra'));

      expect(s.state.ssoAttempt.failure, LoginFailure.unreachable);
    });
  });

  group('the account without a role', () {
    late FakeRoleless roleless;
    late FakeLogin login;
    late Store<AppState> s;

    setUp(() async {
      roleless = FakeRoleless(groups: const ['plant-operators']);
      login = FakeLogin()
        ..info_ = infoWith([ldap])
        ..roleless = roleless;
      s = fakeStore(login: login);
      await fill(s);
      await s.dispatchAndWait(ProbeGatewayAction());
      await s.dispatchAndWait(SetMethodAction('ad'));
    });

    test('no_role keeps the session and shows the screen', () async {
      final status = await s.dispatchAndWait(LogInAction());

      expect(status.isCompletedOk, isTrue);
      final session = s.state.session;
      expect(session.token, isNull, reason: 'not in Studio');
      expect(session.noRole, isTrue);
      expect(session.account, 'olena');
      expect(session.accountMethod, 'ad');
      expect(session.groups, ['plant-operators']);
      expect(s.state.login.password, isNull);
      expect(roleless.closed, isFalse);

      await settle();
      expect(session.access, isNull);
      expect(s.state.session.access!.state, AccessAskState.none);
    });

    test('no_role → ask → given goes in', () async {
      await s.dispatchAndWait(LogInAction());
      await settle();

      await s.dispatchAndWait(AskAccessAction('  Shift lead, line 2  '));

      expect(roleless.asked, ['Shift lead, line 2']);
      expect(s.state.session.access!.state, AccessAskState.open);
      expect(s.state.session.token, isNull);
      await settle();
      // The follow waits for a change of what it has.
      expect(roleless.reads.last.$2, AccessAskState.open);
      expect(roleless.reads.last.$1, const Duration(seconds: 25));

      roleless.answer(
        const AccessAsk(state: AccessAskState.given, roles: ['operator']),
      );
      await s.waitCondition((st) => st.session.token != null);

      expect(roleless.entered, isTrue);
      expect(roleless.closed, isFalse, reason: 'its session lives on');
      expect(s.state.session.noRole, isFalse);
      expect(s.state.session.access, isNull);
      expect(s.state.site.name, 'central');
      expect(s.state.session.lastKind[gw], 'ad');
    });

    test('a role by hand, without a request, goes in too', () async {
      await s.dispatchAndWait(LogInAction());
      await settle();

      roleless.answer(
        const AccessAsk(state: AccessAskState.none, roles: ['viewer']),
      );
      // the watch holds no read while the state is `none`: the next ask
      // reads again
      await s.dispatchAndWait(AskAccessAction('please'));
      roleless.answer(
        const AccessAsk(state: AccessAskState.open, roles: ['viewer']),
      );
      await s.waitCondition((st) => st.session.token != null);

      expect(roleless.entered, isTrue);
    });

    test('declined is shown, and Ask again follows again', () async {
      await s.dispatchAndWait(LogInAction());
      await settle();
      await s.dispatchAndWait(AskAccessAction('please'));
      await settle();

      roleless.answer(const AccessAsk(state: AccessAskState.declined));
      await s.waitCondition(
        (st) => st.session.access?.state == AccessAskState.declined,
      );
      expect(s.state.session.token, isNull);
      expect(s.state.session.noRole, isTrue);

      await s.dispatchAndWait(AskAccessAction('again, with a reason'));
      await settle();
      roleless.answer(
        const AccessAsk(state: AccessAskState.given, roles: ['operator']),
      );
      await s.waitCondition((st) => st.session.token != null);
      expect(roleless.asked, hasLength(2));
    });

    test('reads without an answer end in accessFailed', () async {
      roleless.failures.addAll([
        const SocketException('1'),
        const SocketException('2'),
        const SocketException('3'),
      ]);

      await s.dispatchAndWait(LogInAction());
      await s.waitCondition((st) => st.session.accessFailed);

      expect(s.state.session.noRole, isTrue);
      expect(roleless.reads, hasLength(3));
    });

    test('Sign out drops the session; a late answer changes nothing', () async {
      await s.dispatchAndWait(LogInAction());
      await settle();
      await s.dispatchAndWait(AskAccessAction('please'));
      await settle();

      await s.dispatchAndWait(LeaveNoRoleAction());

      expect(roleless.closed, isTrue);
      expect(s.state.session.noRole, isFalse);
      expect(s.state.session.access, isNull);
      expect(s.state.session.signInMethods, hasLength(1));

      roleless.answer(
        const AccessAsk(state: AccessAskState.given, roles: ['operator']),
      );
      await settle();
      expect(s.state.session.token, isNull);
      expect(roleless.entered, isFalse);
    });

    test(
      'a browser sign-in without a role asks the gateway the name',
      () async {
        final back = FakeSsoReturn();
        final s = fakeStore(
          login: FakeLogin()
            ..info_ = infoWith([oidc])
            ..roleless = roleless,
          ssoReturn: back,
        );
        await s.dispatchAndWait(SetGatewayAction(gw));
        await s.dispatchAndWait(StartSsoAction('entra'));

        back.comeBack('a1');
        await s.waitCondition((st) => st.session.noRole);

        expect(s.state.session.account, 'olena');
        expect(s.state.session.accountMethod, 'entra');
        expect(s.state.session.token, isNull);
      },
    );
  });

  group('Access › Sign-in', () {
    const method = SignInMethodRecord.ldap(
      id: 'ad',
      label: 'Plant directory',
      urls: ['ldaps://dc1.plant'],
      bindDn: 'cn=wyrm,dc=plant',
      userBase: 'ou=people,dc=plant',
    );

    Future<(Store<AppState>, FakeSession)> signedIn() async {
      final session = FakeSession();
      final s = fakeStore(login: FakeLogin(session: session));
      await fill(s);
      await s.dispatchAndWait(LogInAction());
      return (s, session);
    }

    test('loads the methods, the local mode and the requests', () async {
      final (s, session) = await signedIn();
      session.signIn
        ..methods['ad'] = method
        ..local = LocalMode.adminsOnly
        ..requests_.add(
          const AccessRequest(
            id: 'r1',
            user: 'olena',
            message: 'please',
            at: 1,
            state: AccessRequestState.open,
          ),
        );

      await s.dispatchAndWait(LoadSignInMethodsAction());

      final admin = s.state.signInAdmin;
      expect(admin.loaded, isTrue);
      expect(admin.methods.single.id, 'ad');
      expect(admin.local, LocalMode.adminsOnly);
      expect(admin.localSet, isTrue);
      expect(admin.requests.single.user, 'olena');
    });

    test('the requests alone make the attention card of System', () async {
      final (s, session) = await signedIn();
      AccessRequest ask(String id, AccessRequestState state) => AccessRequest(
        id: id,
        user: 'u$id',
        at: 1,
        state: state,
      );
      session.signIn.requests_.addAll([
        ask('r1', AccessRequestState.open),
        ask('r2', AccessRequestState.given),
        ask('r3', AccessRequestState.open),
      ]);

      await s.dispatchAndWait(RetrieveAccessRequestsAction());

      expect(s.state.signInAdmin.requests, hasLength(3));
      expect(s.state.signInAdmin.loaded, isFalse, reason: 'methods not read');
      expect(
        _Read(s.state).attention,
        contains(const AttentionItem.accessRequests(count: 2)),
      );
    });

    test(
      'System reads the requests for an administrator of the gateway',
      () async {
        final (s, session) = await signedIn();

        await s.dispatchAndWait(ShowSystemAction());

        expect(session.signIn.calls, contains('requests'));
      },
    );

    test('System asks for no requests when the session manages no users, '
        'also on a site whose sys it may change', () async {
      // `config` on all of another site's `sys`, and only on a part of
      // the gateway's own: the gateway refuses its user management
      final session = FakeSession(
        who: identityOf(
          subject: 'user:ira',
          site: 'central',
          roles: const ['edge-engineer'],
          max: 'config',
          grants: const [
            ('wy/central/sys/links/**', 'config'),
            ('wy/edge/**', 'config'),
          ],
        ),
      );
      final s = fakeStore(login: FakeLogin(session: session));
      await fill(s);
      await s.dispatchAndWait(LogInAction());
      s.dispatchSync(ViewSiteAction('edge'));
      expect(_Read(s.state).sysConfigReason, isNull);

      await s.dispatchAndWait(ShowSystemAction());

      expect(s.state.system.shown, isTrue, reason: 'System is in the rail');
      expect(session.signIn.calls, isNot(contains('requests')));
    });

    test('creates with the secret, edits keeping it, removes', () async {
      final (s, session) = await signedIn();

      await s.dispatchAndWait(
        SaveSignInMethodAction.create(method, secret: 'bind-pw'),
      );
      expect(session.signIn.secrets['ad'], 'bind-pw');
      expect(s.state.signInAdmin.methods.single.id, 'ad');
      expect(s.state.signInAdmin.selected, 'ad');
      expect('${s.state}', isNot(contains('bind-pw')));

      await s.dispatchAndWait(
        SaveSignInMethodAction.edit(method.copyWith(label: 'AD')),
      );
      expect(session.signIn.secrets['ad'], 'bind-pw', reason: 'kept');
      expect(s.state.signInAdmin.methods.single.label, 'AD');

      await s.dispatchAndWait(SaveSignInMethodAction.remove('ad'));
      expect(s.state.signInAdmin.methods, isEmpty);
      expect(s.state.signInAdmin.selected, isNull);
      expect(
        session.signIn.calls.where((c) => !c.startsWith('settings')),
        containsAllInOrder(['add ad', 'edit ad', 'remove ad']),
      );
    });

    test('a refused save fails and the list is read again', () async {
      final (s, session) = await signedIn();
      session.signIn.fails = WyrmException.of(Status.invalidMessage, 'no host');

      final status = await s.dispatchAndWait(
        SaveSignInMethodAction.create(method, secret: 'x'),
      );

      expect(status.isCompletedFailed, isTrue);
      expect(session.signIn.calls, contains('settings'));
      expect(s.state.signInAdmin.loaded, isTrue);
      expect(s.state.signInAdmin.methods, isEmpty);
    });

    test('tests a method, and a selection of another drops it', () async {
      final (s, session) = await signedIn();
      session.signIn
        ..methods['ad'] = method
        ..testResult = const SignInTestResult(
          steps: [
            SignInTestStep(
              kind: SignInStepKind.connect,
              name: 'connect',
              state: SignInStepState.ok,
              ms: 12,
              detail: 'dc1.plant',
            ),
          ],
        );

      await s.dispatchAndWait(
        TestSignInMethodAction('ad', user: 'olena', password: 'pw'),
      );

      expect(session.signIn.calls, contains('test ad as olena'));
      expect(s.state.signInAdmin.testOf, 'ad');
      expect(s.state.signInAdmin.test!.steps.single.ms, 12);

      await s.dispatchAndWait(SelectSignInMethodAction('ad'));
      expect(s.state.signInAdmin.test, isNotNull);
      await s.dispatchAndWait(SelectSignInMethodAction('other'));
      expect(s.state.signInAdmin.test, isNull);
    });

    test('Sign in as you to test shows the claims, no session', () async {
      final session = FakeSession();
      final back = FakeSsoReturn();
      final s = fakeStore(
        login: FakeLogin(session: session),
        ssoReturn: back,
        newPkce: () => SsoPkce.of('t' * 43),
      );
      await fill(s);
      await s.dispatchAndWait(LogInAction());

      await s.dispatchAndWait(
        StartSsoAction('entra', purpose: SsoPurpose.test),
      );
      expect(session.signIn.started!.purpose, SsoPurpose.test);
      back.comeBack('t1');
      await s.waitCondition((st) => st.signInAdmin.ssoTest != null);

      expect(session.signIn.verifier, 't' * 43);
      expect(s.state.signInAdmin.ssoTest!.name, 'Olena');
      expect(s.state.signInAdmin.testOf, 'entra');
      expect(s.state.session.token, 'user:admin', reason: 'the same session');
      expect(s.state.ssoAttempt, const SsoAttemptState());
    });

    test('the idle lock of an OpenID Connect account: a fresh sign-in '
        'of the same account opens the same session (#269)', () async {
      final session = FakeSession(
        who: identityOf(
          subject: 'user:admin',
          site: 'central',
          roles: const ['admin'],
          max: 'config',
        ).copyWith(source: 'entra'),
      );
      final back = FakeSsoReturn();
      final s = fakeStore(
        login: FakeLogin(session: session),
        ssoReturn: back,
        newPkce: () => SsoPkce.of('c' * 43),
      );
      await fill(s);
      await s.dispatchAndWait(LogInAction());
      final kept = depsOf(s).rawSession;
      s.dispatchSync(LockAction());
      expect(s.state.device.locked, isTrue);

      // another account at the IdP: the lock stays, and says why
      session.signIn.confirmFails = refusal('sso_refused');
      await s.dispatchAndWait(
        StartSsoAction('entra', purpose: SsoPurpose.confirm),
      );
      expect(session.signIn.started!.purpose, SsoPurpose.confirm);
      back.comeBack('t1');
      await s.waitCondition((st) => st.ssoAttempt.failure != null);
      expect(s.state.device.locked, isTrue);
      expect(s.state.ssoAttempt.purpose, SsoPurpose.confirm);

      await s.dispatchAndWait(
        StartSsoAction('entra', purpose: SsoPurpose.confirm),
      );
      back.comeBack('t1');
      await s.waitCondition((st) => !st.device.locked);

      expect(
        session.signIn.calls.where((c) => c == 'sso confirm t1'),
        hasLength(2),
      );
      expect(session.signIn.verifier, 'c' * 43);
      expect(depsOf(s).rawSession, same(kept), reason: 'the same session');
      expect(s.state.session.token, 'user:admin');
      expect(s.state.ssoAttempt, const SsoAttemptState());
    });

    test('a log out while the browser is open ends the sign-in: no '
        'return channel, no verifier, and a late return does nothing '
        '(#269)', () async {
      final session = FakeSession();
      final back = FakeSsoReturn();
      final s = fakeStore(
        login: FakeLogin(session: session),
        ssoReturn: back,
        newPkce: () => SsoPkce.of('c' * 43),
      );
      await fill(s);
      await s.dispatchAndWait(LogInAction());
      s.dispatchSync(LockAction());
      await s.dispatchAndWait(
        StartSsoAction('entra', purpose: SsoPurpose.confirm),
      );
      expect(back.listening, isTrue);
      expect(depsOf(s).sso, isNotNull);

      await s.dispatchAndWait(LogOutAction());

      expect(back.listening, isFalse);
      expect(depsOf(s).sso, isNull);
      expect(s.state.ssoAttempt, const SsoAttemptState());
      back.comeBack('t1');
      await settle();
      expect(
        session.signIn.calls.where((c) => c.startsWith('sso confirm')),
        isEmpty,
      );
      expect(s.state.session.token, isNull);
    });

    for (final fails in [false, true]) {
      test("Cancel while the lock's sign-in only starts: "
          '${fails ? 'a refusal' : 'an answer'} that comes later does '
          'nothing (#269)', () async {
        final session = FakeSession();
        final back = FakeSsoReturn();
        final browser = FakeWebBrowser();
        final s = fakeStore(
          login: FakeLogin(session: session),
          ssoReturn: back,
          webBrowser: browser,
        );
        await fill(s);
        await s.dispatchAndWait(LogInAction());
        s.dispatchSync(LockAction());
        final hold = session.signIn.startHold = Completer<void>();
        final start = s.dispatchAndWait(
          StartSsoAction('entra', purpose: SsoPurpose.confirm),
        );
        await settle();
        expect(session.signIn.started, isNotNull);
        expect(s.state.ssoAttempt.methodId, 'entra');

        await s.dispatchAndWait(CancelSsoAction());
        if (fails) {
          hold.completeError(refusal('idp_unreachable'));
        } else {
          hold.complete();
        }
        final status = await start;

        expect(status.isCompletedOk, isTrue);
        expect(browser.opened, isEmpty);
        expect(back.listening, isFalse);
        expect(s.state.ssoAttempt, const SsoAttemptState());
        expect(s.state.device.locked, isTrue);
        expect(s.state.session.token, isNotNull);
      });
    }

    test('Cancel before the return channel is open: the gateway is not '
        'asked (#269)', () async {
      final session = FakeSession();
      final s = fakeStore(login: FakeLogin(session: session));
      await fill(s);
      await s.dispatchAndWait(LogInAction());
      s.dispatchSync(LockAction());

      final start = s.dispatchAndWait(
        StartSsoAction('entra', purpose: SsoPurpose.confirm),
      );
      await s.dispatchAndWait(CancelSsoAction());
      await start;

      expect(session.signIn.started, isNull);
      expect(s.state.ssoAttempt, const SsoAttemptState());
    });

    test('sets the local mode, also for the log-in page', () async {
      final (s, session) = await signedIn();

      await s.dispatchAndWait(SetLocalModeAction(LocalMode.adminsOnly));

      expect(session.signIn.local, LocalMode.adminsOnly);
      expect(s.state.signInAdmin.local, LocalMode.adminsOnly);
      expect(s.state.session.localMode, LocalAccess.adminsOnly);
    });

    test('answers a request: give with a time, decline', () async {
      final (s, session) = await signedIn();
      const r1 = AccessRequest(
        id: 'r1',
        user: 'olena',
        at: 1,
        state: AccessRequestState.open,
      );
      final r2 = r1.copyWith(id: 'r2', user: 'ivan');
      session.signIn.requests_.addAll([r1, r2]);

      await s.dispatchAndWait(
        AnswerAccessRequestAction.give(r1, role: 'operator', until: 99),
      );
      expect(session.signIn.calls, contains('give r1 operator until 99'));
      expect(s.state.signInAdmin.requests.single.id, 'r2');

      await s.dispatchAndWait(AnswerAccessRequestAction.decline(r2));
      expect(session.signIn.calls, contains('decline r2'));
      expect(s.state.signInAdmin.requests, isEmpty);
    });

    test('checks a person, adds and drops a role by hand', () async {
      final (s, session) = await signedIn();
      session.signIn.people['olena'] = const GatewayUserDetail(
        name: 'olena',
        roles: [],
        source: 'ad',
        groups: ['plant-operators'],
      );

      await s.dispatchAndWait(CheckPersonAction(' olena '));
      expect(s.state.signInAdmin.person!.groups, ['plant-operators']);

      await s.dispatchAndWait(SetHandRoleAction.add('olena', 'engineer'));
      expect(s.state.signInAdmin.person!.byHand.single.role, 'engineer');

      await s.dispatchAndWait(SetHandRoleAction.drop('olena', 'engineer'));
      expect(s.state.signInAdmin.person!.byHand, isEmpty);

      await s.dispatchAndWait(SignOutPersonAction('olena'));
      expect(session.signIn.calls.last, 'sign-out olena');

      await s.dispatchAndWait(CheckPersonAction(null));
      expect(s.state.signInAdmin.person, isNull);

      final status = await s.dispatchAndWait(CheckPersonAction('nobody'));
      expect(status.isCompletedFailed, isTrue);
    });

    test(
      'Roles by hand of a company account opens Sign-in on the person',
      () async {
        final (s, session) = await signedIn();
        session.signIn
          ..methods['ad'] = method
          ..people['olena'] = const GatewayUserDetail(
            name: 'olena',
            roles: [],
            source: 'ad',
            groups: ['plant-operators'],
          );

        await s.dispatchAndWait(OpenPersonAction('olena'));

        expect(s.state.access.tab, AccessTab.signIn);
        expect(s.state.signInAdmin.loaded, isTrue, reason: 'the tab is read');
        expect(s.state.signInAdmin.person!.name, 'olena');
      },
    );
  });

  group('what is kept', () {
    test('the kind of account used last, per gateway, with Remember', () async {
      final storage = InMemoryKeyValueStorage();
      final persistor = AppPersistor(storage);
      final before = AppState.initial();
      final now = before.copyWith.session(
        lastKind: {gw: 'ad', 'https://b:8445': 'local'}.lock,
      );

      await persistor.persistDifference(
        lastPersistedState: before,
        newState: now,
      );
      final read = await persistor.readState();
      expect(read!.session.lastKind.unlock, {
        gw: 'ad',
        'https://b:8445': 'local',
      });
      expect(read.session.token, isNull);

      await persistor.persistDifference(
        lastPersistedState: now,
        newState: now.copyWith.login(remember: false),
      );
      expect((await persistor.readState())!.session.lastKind, isEmpty);
    });
  });

  group('the loopback return', () {
    test('one request with the attempt and the code, then closed', () async {
      final channel = LoopbackSsoReturn();
      final got = Completer<SsoReturned>();
      final address = await channel.open(got.complete);
      expect(address.host, '127.0.0.1');
      expect(address.path, '/sso');

      final http = HttpClient();
      addTearDown(() => http.close(force: true));
      // Something else on the port first: no return, still listening.
      final stray = await (await http.getUrl(address.resolve('/favicon.ico')))
          .close();
      await stray.drain<void>();
      expect(stray.statusCode, HttpStatus.notFound);

      final res = await (await http.getUrl(
        address.replace(queryParameters: {'attempt': 'a1', 'code': 'c 1'}),
      )).close();
      final page = await res.transform(const SystemEncoding().decoder).join();
      expect(res.statusCode, HttpStatus.ok);
      expect(page, contains('You can close this tab'));
      final returned = await got.future;
      expect(returned.attempt, 'a1');
      expect(returned.code, 'c 1');

      await expectLater(
        http.getUrl(address).then((r) => r.close()),
        throwsA(isA<Exception>()),
      );
      await channel.close();
    });

    test('a stop while the port only opens closes it, and a listen after '
        'it keeps its own (#269)', () async {
      final got = <SsoReturned>[];
      final service = SsoReturnService(
        listener: _Returns(got.add),
        channel: LoopbackSsoReturn(),
      );
      final http = HttpClient();
      addTearDown(() => http.close(force: true));
      Future<HttpClientResponse> ask(Uri at) =>
          http.getUrl(at).then((r) => r.close());

      final first = service.listen();
      final stopped = service.stop();
      final second = service.listen();
      final gone = await first;
      await stopped;
      final open = await second;

      await expectLater(ask(gone), throwsA(isA<Exception>()));
      final res = await ask(
        open.replace(queryParameters: {'attempt': 'a2', 'code': 'c2'}),
      );
      await res.drain<void>();
      expect(res.statusCode, HttpStatus.ok);

      final last = service.listen();
      await service.stop();
      await expectLater(ask(await last), throwsA(isA<Exception>()));
      expect(got.map((r) => r.attempt), ['a2']);
    });

    test('a link is a return only at wyrm-studio://sso', () {
      final r = SsoReturned.of(
        Uri.parse('wyrm-studio://sso?attempt=a&code=c'),
      )!;
      expect((r.attempt, r.code), ('a', 'c'));
      expect(
        SsoReturned.of(Uri.parse('wyrm-studio://other?attempt=a&code=c')),
        isNull,
      );
      expect(SsoReturned.of(Uri.parse('wyrm-studio://sso?attempt=a')), isNull);
    });
  });
}

/// Hands each return to [onBack].
class _Returns implements SsoReturnServiceListener {
  _Returns(this.onBack);

  final void Function(SsoReturned returned) onBack;

  @override
  void onReturn(SsoReturned returned) => onBack(returned);
}
