import '../../app_state.dart';
import '../../common/action.dart';

/// A read under site [name] failed because its broker could not be
/// reached while the gateway socket stayed up (docs/design/specs/offline.md
/// §2, case B): what Studio shows of it is stale from now on, until an
/// answer of its own comes. The time it was first missed stays. Only a
/// broker reached through another one is ever unreached: a link of the
/// site logged into that stops answering does not make that site away.
class SiteUnreachedAction extends Action {
  SiteUnreachedAction(this.name);

  final String name;

  @override
  AppState? reduce() {
    if (!state.site.connected ||
        !site.reachedThrough(name) ||
        state.site.unreached.containsKey(name)) {
      return null;
    }
    return state.copyWith.site(
      unreached: state.site.unreached.add(name, deps.clock().toUtc()),
    );
  }
}
