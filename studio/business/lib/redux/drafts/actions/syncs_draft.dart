import 'package:flutter/foundation.dart' show protected;

import '../../../wyrm/drafts/draft_shown.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// An action after which the inbox's own bridge follows the page on screen
/// (`AppDependencies.draftBridge`).
mixin SyncsDraft on Action {
  var _follow = false;

  /// [next], the state this action returns: the bridge follows it. A null
  /// one changes nothing, and nothing is followed: what the bridge tells
  /// at once would ask for it again, without end.
  @protected
  AppState? followed(AppState? next) {
    _follow = next != null;
    return next;
  }

  @override
  void after() {
    super.after();
    if (!_follow) {
      return;
    }
    afterSafely(() {
      final shown = draftPageOf(state);
      final page = shown?.page;
      if (shown == null || page == null) {
        deps.draftBridge.close();
        return;
      }
      deps.draftBridge.sync(
        shown.bindings,
        menu: page.params.values.toSet(),
        root: shown.root,
      );
    });
  }
}
