import '../../app_state.dart';
import '../../common/action.dart';

/// The switch of the log-in form (company-signin.md §1): `local`
/// (`localMethod`) or the id of an LDAP method; null goes back to the kind
/// of account used last on this gateway. A failure the page showed for
/// the other choice goes.
class SetMethodAction extends Action {
  SetMethodAction(this.method);

  final String? method;

  @override
  AppState? reduce() => state.login.method == method
      ? null
      : state.copyWith.login(
          method: method,
          failure: null,
          reason: null,
          refusal: null,
        );
}
