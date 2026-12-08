import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/sign_in.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'load_sign_in_methods_action.dart';

/// Adds, changes or removes a company sign-in method (Access › Sign-in,
/// `POST`/`PUT`/`DELETE /api/sign-in/methods[/<id>]`). [secret] is the
/// client secret or the bind password: required for a new method, and on
/// a change null keeps the stored one. It goes to the gateway only; it is
/// never kept in the state or logged. The list is read again afterwards,
/// also after a refusal: it shows what is.
class SaveSignInMethodAction extends Action with WaitingAction {
  /// A new method.
  SaveSignInMethodAction.create(SignInMethodRecord this.method, {this.secret})
    : _op = _Op.create,
      id = method.id;

  /// A change of the method with [method]'s id.
  SaveSignInMethodAction.edit(SignInMethodRecord this.method, {this.secret})
    : _op = _Op.edit,
      id = method.id;

  /// The method [id] goes; who signed in with it keeps the account
  /// record and can no longer sign in.
  SaveSignInMethodAction.remove(this.id)
    : _op = _Op.remove,
      method = null,
      secret = null;

  final _Op _op;
  final String id;
  final SignInMethodRecord? method;
  final String? secret;

  @override
  Future<AppState?> reduce() async {
    try {
      await signInCall<void>(
        this,
        'sign-in/methods',
        (c) => switch ((_op, method)) {
          (_Op.create, final m?) => c.addMethod(m, secret: secret),
          (_Op.edit, final m?) => c.editMethod(m, secret: secret),
          _ => c.removeMethod(id),
        },
        thing: id,
        write: true,
      );
    } finally {
      if (deps.session != null) {
        await dispatchAndWait(LoadSignInMethodsAction(quiet: true));
      }
    }
    // A saved method is the open one; a removed one closes.
    return state.copyWith.signInAdmin(
      selected: _op == _Op.remove ? null : id,
      test: null,
      ssoTest: null,
      testOf: null,
    );
  }
}

enum _Op { create, edit, remove }
