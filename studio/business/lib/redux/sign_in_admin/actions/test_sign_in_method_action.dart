import '../../../wyrm/sign_in.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Test* of a company sign-in method (`POST /api/sign-in/methods/<id>/test`):
/// the gateway's steps with their time and what each found
/// (`signInAdmin.test`, of the method `signInAdmin.testOf`). With [user]
/// and [password] an LDAP test also finds and binds that person; the
/// password goes to the gateway only. The browser test of an OIDC method
/// is `StartSsoAction(id, purpose: SsoPurpose.test)`.
class TestSignInMethodAction extends Action with WaitingAction {
  TestSignInMethodAction(this.id, {this.user, this.password});

  final String id;
  final String? user;
  final String? password;

  @override
  Future<AppState?> reduce() async {
    final result = await signInCall(
      this,
      'sign-in/test',
      (c) => c.testMethod(id, user: user, password: password),
      thing: id,
    );
    return state.copyWith.signInAdmin(
      test: result,
      testOf: id,
      ssoTest: null,
    );
  }
}
