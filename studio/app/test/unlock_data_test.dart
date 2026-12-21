import 'package:app/mappers/log_in_mappers.dart';
import 'package:app/mappers/sign_in_mappers.dart';
import 'package:business/redux/app_state.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/host_platform.dart';
import 'package:models/sign_in_mark.dart';
import 'package:models/sign_in_method.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:ui/pages/log_in_data.dart';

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
}

class _Reader with Selectors, NothingInFlight {
  _Reader(this.state);

  @override
  final AppState state;
}
