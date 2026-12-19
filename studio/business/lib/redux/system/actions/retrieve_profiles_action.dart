import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/call_refusal.dart';
import 'package:models/profile_info.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../site/actions/site_unreached_action.dart';

/// The device profiles the admin publishes: the names under `pub` and the
/// point count of each `pub/<name>/~meta`.
///
/// A broker that does not list `pub` (wyrmd 0.1.0 answers `not_found`: its
/// profiles are read one by one by name) leaves the list empty and its
/// answer in `system.profilesNote`, which the screen shows instead of rows.
class RetrieveProfilesAction extends Action with WaitingAction {
  @override
  Future<AppState?> reduce() async {
    final root = site.root;
    if (root == null) {
      return null;
    }
    final api = deps.wyrm;
    final List<Child> names;
    try {
      names = await api.children('$root/pub');
    } on WyrmException catch (e) {
      if (lostReach(e)) {
        // Its broker is not there: the profiles read before stay, shown
        // stale (docs/design/specs/offline.md §4).
        dispatchSync(SiteUnreachedAction(site.viewed ?? ''));
        return null;
      }
      return state.copyWith.system(
        profiles: const IListConst([]),
        profilesNote: CallRefusal(status: e.status, message: e.message),
      );
    }
    final profiles = await Future.wait([
      for (final c in names)
        api
            .meta('$root/pub/${c.name}')
            .then<ProfileInfo>(
              (m) => ProfileInfo(
                name: c.name,
                points: m.children?.length ?? m.childrenCount ?? 0,
              ),
              onError: (Object _) => ProfileInfo(name: c.name),
            ),
    ]);
    return state.copyWith.system(profiles: profiles.lock, profilesNote: null);
  }
}
