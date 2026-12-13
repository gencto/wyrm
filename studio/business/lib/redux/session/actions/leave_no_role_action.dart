import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// *Sign out* on the no-role screen: the session without a role is
/// dropped and the log-in form is back. The request stays with the
/// administrators.
class LeaveNoRoleAction extends Action {
  @override
  Future<AppState?> reduce() async {
    await deps.dropRoleless();
    return state.copyWith.session(
      noRole: false,
      account: null,
      accountMethod: null,
      groups: const IListConst([]),
      access: null,
      accessFailed: false,
    );
  }
}
