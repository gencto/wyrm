import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/site_state.dart';

/// An answer of their own came from [sites] (a value, a list): they are
/// reached again, and their tables are read again rather than cached
/// (docs/design/specs/offline.md §2).
class SiteAnsweredAction extends Action {
  SiteAnsweredAction(this.sites);

  final Iterable<String> sites;

  @override
  AppState? reduce() {
    final next = answered(state.site, sites);
    return identical(next, state.site) ? null : state.copyWith(site: next);
  }

  /// [s] with [sites] answered; [s] itself when nothing changes.
  static SiteState answered(SiteState s, Iterable<String> sites) {
    final gone = {
      for (final site in sites)
        if (s.unreached.containsKey(site) || s.cachedAt.containsKey(site)) site,
    };
    if (gone.isEmpty) {
      return s;
    }
    return s.copyWith(
      unreached: s.unreached.removeWhere((k, _) => gone.contains(k)),
      cachedAt: s.cachedAt.removeWhere((k, _) => gone.contains(k)),
    );
  }

  /// The sites of [keys].
  static Set<String> sitesOf(Iterable<String> keys) => {
    for (final k in keys) ?siteOf(k),
  };
}
