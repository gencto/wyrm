import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/live_set.dart';
import 'package:wyrm_client/wyrm_client.dart' show Perm, SiteSection;

import '../../app_state.dart';
import '../../common/action.dart';
import '../../live/actions/follow_action.dart';
import 'retrieve_sites_action.dart';

/// Keeps the site switcher live while the shell is shown (`site.follow`):
/// the live list of the home site's `downstream`. A broker authorized
/// there shows only once it has its certificate and has connected, seconds
/// after Authorize; one read after Authorize would miss it, so the list
/// says when (`FollowListAction` reads the sites again with
/// `RetrieveSitesAction`).
///
/// [show] true reads the sites and starts following, false stops it. A
/// role that does not list `downstream` follows nothing (ADR 0062). The
/// shell starts it; log out ends it with the whole state (`loggedOut`) and
/// the lists (`LiveListsService.detach`).
class FollowSitesAction extends Action {
  FollowSitesAction({required this.show});

  final bool show;

  @override
  Future<AppState?> reduce() async {
    final before = site.follow;
    final home = site.name;
    final LiveSet? after;
    if (!show) {
      after = null;
    } else if (home == null ||
        !site.reaches(SiteSection.downstream, Perm.list)) {
      after = const LiveSet();
    } else {
      after = LiveSet(lists: ['wy/$home/downstream'].lock);
    }
    if (after == before) {
      return null;
    }
    // the list is followed before the read starts, so a broker that comes
    // while it runs is told by the list
    dispatchSync(FollowAction(before, after), notify: false);
    dispatchSync(_Follow(after), notify: false);
    if (before == null && after != null) {
      // the shell comes on screen: the switcher is read once now; the list
      // then tells only what moves
      await dispatchAndWait(RetrieveSitesAction());
    }
    return null;
  }
}

/// What the switcher follows ([follow]).
class _Follow extends Action {
  _Follow(this.follow);

  final LiveSet? follow;

  @override
  AppState? reduce() => state.copyWith.site(follow: follow);
}
