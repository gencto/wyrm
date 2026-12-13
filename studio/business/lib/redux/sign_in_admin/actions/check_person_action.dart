import '../../../wyrm/sign_in.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Check a person* (`GET /api/users/<name>`): where the account comes
/// from, the groups sent last, the roles they give and the roles given by
/// hand (`signInAdmin.person`). A null [name] closes the card.
class CheckPersonAction extends Action with WaitingAction {
  CheckPersonAction(this.name);

  final String? name;

  @override
  Future<AppState?> reduce() async {
    final who = name?.trim() ?? '';
    if (who.isEmpty) {
      return state.signInAdmin.person == null
          ? null
          : state.copyWith.signInAdmin(person: null);
    }
    final person = await signInCall(
      this,
      'users',
      (c) => c.user(who),
      thing: who,
    );
    return state.copyWith.signInAdmin(person: person);
  }
}
