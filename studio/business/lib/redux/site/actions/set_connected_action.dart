import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// The gateway socket opened ([connected]) or was lost: since when it is
/// lost (docs/design/specs/offline.md §2, case A); every site's reads
/// answer again once it is back, so the sites missed are forgotten.
class SetConnectedAction extends Action {
  SetConnectedAction(this.connected);

  final bool connected;

  @override
  AppState? reduce() {
    if (state.site.connected == connected) {
      return null;
    }
    return state.copyWith.site(
      connected: connected,
      lostAt: connected ? null : deps.clock().toUtc(),
      unreached: connected ? const IMapConst({}) : state.site.unreached,
    );
  }
}
