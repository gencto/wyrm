import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import '../../login/actions/log_in_action.dart';

/// One answer of the long poll that follows the access request of the
/// account without a role (`GET /api/access-request?wait=&have=`, run by
/// `AccessWatchService` from the sign-in that found no role and from
/// `AskAccessAction`, until given or declined):
///
/// - a role given (by an answer to the request, or by hand) → the session
///   gets its broker client and Studio goes in as after any log-in;
/// - asked, declined → shown (`session.access`);
/// - [FollowAccessAction.lost]: reads in a row had no answer →
///   `session.accessFailed`; *Ask again* starts the following again.
///
/// An answer that comes after the session was left changes nothing.
class FollowAccessAction extends Action {
  FollowAccessAction(AccessAsk this.ask);

  /// The following ended without an answer.
  FollowAccessAction.lost() : ask = null;

  final AccessAsk? ask;

  @override
  Future<AppState?> reduce() async {
    final roleless = deps.roleless;
    if (roleless == null || !state.session.noRole) {
      return null;
    }
    final ask = this.ask;
    if (ask == null) {
      return state.session.accessFailed
          ? null
          : state.copyWith.session(accessFailed: true);
    }
    if (ask.roles.isEmpty && ask.state != AccessAskState.given) {
      return state.session.access == ask && !state.session.accessFailed
          ? null
          : state.copyWith.session(access: ask, accessFailed: false);
    }
    // A role was given: the session becomes the one in use.
    final account = state.session.account ?? '';
    final session = await roleless.enter();
    if (!identical(deps.roleless, roleless)) {
      await session.close();
      return null;
    }
    // Its gateway session lives on in [session].
    await deps.dropRoleless(entered: true);
    final opened = await openedSession(this, session, account, roleless.base);
    return opened.copyWith(
      login: opened.login.copyWith(
        password: null,
        step: 0,
        failure: null,
        reason: null,
        refusal: null,
        preload: 0,
        preloadLate: const IListConst([]),
      ),
    );
  }
}
