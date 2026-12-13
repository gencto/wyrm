import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// The access requests alone (`GET /api/access-requests`), for the card
/// `<n> people ask for access` of System's attention panel
/// (company-signin.md §2). Quiet: a session that is no administrator of
/// the gateway, or a read that fails, leaves the requests as they are,
/// and the panel shows no card for them. Notifies only when they changed.
class RetrieveAccessRequestsAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final session = deps.session;
    if (session == null) {
      return null;
    }
    final List<AccessRequest> read;
    try {
      read = await session.signIn.requests();
    } on WyrmException {
      return null;
    }
    final requests = read.lock;
    return requests == state.signInAdmin.requests
        ? null
        : state.copyWith.signInAdmin(requests: requests);
  }
}
