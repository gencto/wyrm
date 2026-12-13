import '../../../wyrm/sign_in.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// A role by hand on a company account (`POST /api/users/<n>/hand-roles`,
/// `DELETE /api/users/<n>/hand-roles/<role>`): added for good or until a
/// time, or dropped. The person is read again (`signInAdmin.person`).
class SetHandRoleAction extends Action with WaitingAction {
  /// Adds [role] to [name], until [until] (seconds since the epoch) when
  /// given.
  SetHandRoleAction.add(this.name, this.role, {this.until}) : _add = true;

  /// Drops the by-hand [role] of [name].
  SetHandRoleAction.drop(this.name, this.role) : _add = false, until = null;

  final String name;
  final String role;
  final int? until;
  final bool _add;

  @override
  Future<AppState?> reduce() async {
    final person = await signInCall(
      this,
      'hand-roles',
      (c) async {
        if (_add) {
          await c.addHandRole(name, role, until: until);
        } else {
          await c.dropHandRole(name, role);
        }
        return c.user(name);
      },
      thing: name,
      write: true,
    );
    return state.copyWith.signInAdmin(person: person);
  }
}
