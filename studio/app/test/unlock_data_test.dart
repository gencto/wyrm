import 'package:app/mappers/log_in_mappers.dart';
import 'package:app/mappers/sign_in_mappers.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/sso_attempt/models/sso_attempt_state.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/host_platform.dart';
import 'package:models/login_failure.dart';
import 'package:models/sign_in_mark.dart';
import 'package:models/sign_in_method.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:models/sso_step.dart';
import 'package:models/unlock_stage.dart';
import 'package:ui/pages/log_in_data.dart';
import 'package:wyrm_client/wyrm_client.dart' show DevicePolicy, SsoPurpose;

/// *Welcome back* of a device key (company-signin.md §1 *Welcome*): the
/// card says *via* the method the key's account signs in with
/// (`device.keyMethod`), and an OpenID Connect account gets the method's
/// button where the card would ask for a password (#269).
void main() {
  const entra = SignInMethod(
    id: 'entra',
    kind: SignInMethodKind.oidc,
    label: 'Microsoft Entra ID',
    mark: SignInMark.microsoft,
  );
  const corp = SignInMethod(
    id: 'corp',
    kind: SignInMethodKind.ldap,
    label: 'CORP',
    mark: SignInMark.directory,
  );

  UnlockData of(String? keyMethod) {
    final s = AppState.initial();
    final state = s.copyWith(
      session: s.session.copyWith(signInMethods: const [entra, corp].lock),
      device: s.device.copyWith(keyMethod: keyMethod),
    );
    return unlockDataOf(_Reader(state), UnlockForm.unlock, HostPlatform.macos);
  }

  test('an OpenID Connect account: via its label, and its button', () {
    final u = of('entra');
    expect(u.via, 'Microsoft Entra ID');
    expect(u.sso?.id, 'entra');
    expect(u.sso?.label, 'Microsoft Entra ID');
  });

  test('a directory account: via its label, and no button', () {
    final u = of('corp');
    expect(u.via, 'CORP');
    expect(u.sso, isNull);
  });

  test('a local account, or a method the gateway no longer offers: no via', () {
    for (final m in ['local', 'gone', null]) {
      final u = of(m);
      expect((u.via, u.sso), (null, null), reason: '$m');
    }
  });

  test('the idle lock: the button of an OpenID Connect account only', () {
    SsoMethodData? lockOf(String? method) {
      final s = AppState.initial();
      return lockSsoOf(
        _Reader(
          s.copyWith(
            session: s.session.copyWith(
              signInMethods: const [entra, corp].lock,
            ),
            site: s.site.copyWith(method: method),
          ),
        ),
      );
    }

    expect(lockOf('entra')?.id, 'entra');
    expect(lockOf('entra')?.label, 'Microsoft Entra ID');
    for (final m in ['corp', 'local', 'gone', null]) {
      expect(lockOf(m), isNull, reason: '$m');
    }
  });

  test('the idle lock while its sign-in waits for the browser: busy, so a '
      'second press starts nothing, and it can be opened again (#269)', () {
    SsoMethodData? lockWith(SsoAttemptState attempt) {
      final s = AppState.initial();
      return lockSsoOf(
        _Reader(
          s.copyWith(
            session: s.session.copyWith(
              signInMethods: const [entra, corp].lock,
            ),
            site: s.site.copyWith(method: 'entra'),
            ssoAttempt: attempt,
          ),
        ),
      );
    }

    final idle = lockWith(const SsoAttemptState());
    expect((idle?.busy, idle?.waiting, idle?.canReopen), (false, false, false));

    // the browser is not open yet: busy, so the lock can cancel it
    final starting = lockWith(
      const SsoAttemptState(methodId: 'entra', purpose: SsoPurpose.confirm),
    );
    expect(
      (starting?.busy, starting?.waiting, starting?.canReopen),
      (true, false, false),
    );

    final failed = lockWith(
      const SsoAttemptState(
        methodId: 'entra',
        purpose: SsoPurpose.confirm,
        failure: LoginFailure.idpUnreachable,
      ),
    );
    expect((failed?.busy, failed?.waiting), (false, false));

    final open = lockWith(
      const SsoAttemptState(
        methodId: 'entra',
        purpose: SsoPurpose.confirm,
        attempt: 'a1',
        url: 'https://idp.example/authorize',
        step: SsoStep.waitingForIdp,
      ),
    );
    expect((open?.busy, open?.waiting, open?.canReopen), (true, true, true));

    // a sign-in of the log-in page, or a test's, is not the lock's
    final other = lockWith(
      const SsoAttemptState(
        methodId: 'entra',
        attempt: 'a1',
        url: 'https://idp.example/authorize',
        step: SsoStep.waitingForIdp,
      ),
    );
    expect((other?.busy, other?.waiting), (false, false));
  });

  group("the days between full sign-ins are the account's own (#269)", () {
    const entra7 = SignInMethod(
      id: 'entra',
      kind: SignInMethodKind.oidc,
      label: 'Microsoft Entra ID',
      mark: SignInMark.microsoft,
      reauthDays: 7,
    );
    AppState with_(
      List<SignInMethod> methods, {
      String? keyMethod,
      String? method,
      String? source,
    }) {
      final s = AppState.initial();
      return s.copyWith(
        session: s.session.copyWith(
          signInMethods: methods.lock,
          token: 'user:olena',
        ),
        device: s.device.copyWith(
          keyMethod: keyMethod,
          stage: UnlockStage.offer,
          policy: const DevicePolicy(enabled: true, passwordEveryDays: 45),
        ),
        site: s.site.copyWith(method: method, source: source),
      );
    }

    int? due(List<SignInMethod> methods, String? keyMethod) => unlockDataOf(
      _Reader(with_(methods, keyMethod: keyMethod)),
      UnlockForm.signedOut,
      HostPlatform.macos,
    ).passwordEveryDays;

    test("password_due: the method's reauth_days, the policy's days for a "
        'local key, none from an older gateway', () {
      expect(due(const [entra7, corp], 'entra'), 7);
      expect(due(const [entra7, corp], 'local'), 45);
      expect(due(const [entra7, corp], null), 45);
      // `corp` and `entra` as an older gateway sends them
      expect(due(const [entra, corp], 'entra'), isNull);
      expect(due(const [entra7, corp], 'corp'), isNull);
      expect(due(const [entra7], 'gone'), isNull);
    });

    test('the offer of a device key', () {
      OfferData? offer(
        List<SignInMethod> methods,
        String method,
        String? via,
      ) => offerDataOf(
        _Reader(with_(methods, method: method, source: via)),
        HostPlatform.macos,
      );

      final company = offer(const [entra7], 'entra', 'Microsoft Entra ID');
      expect(
        (company?.via, company?.passwordEveryDays),
        (
          'Microsoft Entra ID',
          7,
        ),
      );
      final older = offer(const [entra], 'entra', 'Microsoft Entra ID');
      expect(
        (older?.via, older?.passwordEveryDays),
        (
          'Microsoft Entra ID',
          null,
        ),
      );
      final local = offer(const [entra7], 'local', null);
      expect((local?.via, local?.passwordEveryDays), (null, 45));
    });
  });

  test('a method of a kind this Studio does not know: named, never a '
      'button or a directory, and the local form is open (#269)', () {
    const later = SignInMethod(
      id: 'pass',
      kind: SignInMethodKind.unknown,
      label: 'Passkeys',
      mark: SignInMark.generic,
    );
    final s = AppState.initial();
    SignInData? of(List<SignInMethod> methods) => signInDataOf(
      _Reader(
        s.copyWith(session: s.session.copyWith(signInMethods: methods.lock)),
      ),
    );

    final only = of(const [later])!;
    expect(only.newer, ['Passkeys']);
    expect(only.sso, isEmpty);
    expect(only.directories, isEmpty);
    expect(only.localOpen, isTrue, reason: 'no button, so no link to it');

    final mixed = of(const [entra, later, corp])!;
    expect(mixed.newer, ['Passkeys']);
    expect(mixed.sso.map((m) => m.id), ['entra']);
    expect(mixed.directories.map((d) => d.id), ['corp']);
    expect(of(const [entra])!.newer, isEmpty);
  });
}

class _Reader with Selectors, NothingInFlight {
  _Reader(this.state);

  @override
  final AppState state;
}
