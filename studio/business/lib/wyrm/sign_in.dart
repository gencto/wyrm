import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/answer_fault.dart';
import 'package:models/error_call.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:models/login_failure.dart';
import 'package:models/sign_in_mark.dart';
import 'package:models/sign_in_method.dart';
import 'package:models/sign_in_method_kind.dart';
import 'package:models/studio_error.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../redux/app_state.dart';
import '../redux/common/action.dart';
import 'failures.dart';
import 'session.dart';

/// A method of `/api/info` `sign_in` as the log-in page draws it. The wire
/// enums were decoded by `SignInOption.fromValue`; this maps them to the
/// domain's.
SignInMethod signInMethodOf(SignInOption o) => SignInMethod(
  id: o.id,
  kind: switch (o.kind) {
    SourceKind.oidc => SignInMethodKind.oidc,
    SourceKind.ldap => SignInMethodKind.ldap,
    SourceKind.unknown => SignInMethodKind.unknown,
  },
  label: o.label,
  reauthDays: o.reauthDays,
  mark: switch (o.icon) {
    SignInIcon.microsoft => SignInMark.microsoft,
    SignInIcon.google => SignInMark.google,
    SignInIcon.keycloak => SignInMark.keycloak,
    SignInIcon.generic => SignInMark.generic,
    SignInIcon.directory => SignInMark.directory,
  },
);

/// How the log-in page draws the gateway's refusal [r] (company-signin.md
/// §1 *Answers and their screens*); null for `no_role`, which is no
/// failure: the session stays and the no-role screen shows.
LoginFailure? loginFailureOf(SignInRefusal r) => switch (r) {
  SignInRefusal.localNotAllowed => LoginFailure.localNotAllowed,
  SignInRefusal.directoryUnreachable => LoginFailure.directoryUnreachable,
  SignInRefusal.idpUnreachable => LoginFailure.idpUnreachable,
  SignInRefusal.accountDisabled => LoginFailure.accountDisabled,
  SignInRefusal.nameClash => LoginFailure.nameClash,
  SignInRefusal.ssoCancelled => LoginFailure.ssoCancelled,
  SignInRefusal.ssoRefused => LoginFailure.ssoRefused,
  SignInRefusal.noRole => null,
};

/// Why a log-in was refused, as the page draws it: the failure and what
/// a typed refusal names (the directory's label and hosts, the IdP's
/// host, the clashing name).
final class LoginRefused {
  const LoginRefused(this.failure, [this.facts]);

  /// Of the refusal [e]: a typed one of ADR 0060, else a wrong user or
  /// password (`permission_denied`), else no usable answer.
  factory LoginRefused.of(WyrmException e) {
    if (e.signInRefusal case final r?) {
      if (loginFailureOf(r) case final f?) {
        return LoginRefused(f, e.facts.isEmpty ? null : e.facts);
      }
    }
    return LoginRefused(
      e.status == StatusCode.of(Status.permissionDenied)
          ? LoginFailure.wrong
          : LoginFailure.unreachable,
    );
  }

  final LoginFailure failure;
  final RefusalFacts? facts;
}

/// Runs one call of Access › Sign-in ([name], on [thing]) on the session
/// in use; a refusal of the gateway and a call that did not arrive leave
/// as the [StudioException] every screen shows. [write] marks a call that
/// changes the gateway.
Future<T> signInCall<T>(
  Action a,
  String name,
  Future<T> Function(SignInCalls calls) call, {
  String? thing,
  bool write = false,
}) async {
  final session = a.deps.session;
  if (session == null) {
    throw StudioException(
      const StudioError(
        kind: ErrorKind.reach,
        hint: ErrorHint.notConnected(),
      ),
    );
  }
  try {
    return await call(session.signIn);
  } on WyrmException catch (e) {
    throw StudioException.refused(
      e,
      call: ErrorCall.named(name),
      thing: thing,
      write: write,
    );
  } on StudioException {
    rethrow;
  } on Object catch (e) {
    throw StudioException.hinted(
      ErrorKind.reach,
      // what was thrown may say the URL it was asked on: its type only
      ErrorHint.noAnswer(AnswerFault.failed('${e.runtimeType}')),
      call: ErrorCall.named(name),
      thing: thing,
    );
  }
}

/// The state with Access › Sign-in as the gateway has it now: the
/// methods, the local accounts' mode and the access requests.
Future<AppState> signInAdminRead(Action a) async {
  final (settings, requests) = await signInCall(
    a,
    'sign-in/methods',
    (c) async => (await c.settings(), await c.requests()),
  );
  final admin = a.state.signInAdmin;
  final selected = admin.selected;
  return a.state.copyWith(
    signInAdmin: admin.copyWith(
      methods: settings.methods.lock,
      local: settings.local,
      localSet: settings.localSet,
      requests: requests.lock,
      loaded: true,
      // a method that is gone is no longer the open one
      selected: settings.methods.any((m) => m.id == selected) ? selected : null,
    ),
  );
}
