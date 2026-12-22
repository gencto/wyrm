import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import '../../discovery/models/discovery_state.dart';
import '../models/session_state.dart';

/// Ends the session (docs/studio.md §5.1): closes every subscription and the
/// client, and empties every slice the broker filled. Theme, language and the
/// last gateway and user stay; the auth guard sees the token go and shows the
/// log-in page.
class LogOutAction extends Action with WaitingAction {
  @override
  Future<AppState> reduce() async {
    // a browser sign-in that waits (the idle lock's, a test's) ends with
    // the session: no verifier is kept and nothing listens for a return
    deps.sso = null;
    await deps.ssoReturn.stop();
    // a log out by the person forgets what was kept for them
    // (offline.md §3), on disk and in memory
    await deps.answerCache.forget();
    await deps.detach();
    await deps.dropRoleless();
    return loggedOut(state);
  }
}

/// [s] after a log out: what the broker filled is gone. Theme, language,
/// the log-in form without its password and the device unlock (what this
/// computer offers, the key of the form's user and why it last stopped)
/// stay, so the log-in page shows the same unlock again (ADR 0050). The
/// CAs pinned per gateway stay too (ADR 0050 §2.3): a pin is the person's
/// trust decision, not the session's, and the log-in page reaches a
/// gateway of a site CA only through it.
AppState loggedOut(AppState s) => AppState.initial().copyWith(
  theme: s.theme,
  discovery: DiscoveryState(pins: s.discovery.pins),
  language: s.language,
  connectivity: s.connectivity,
  login: s.login.copyWith(password: null),
  // what the log-in page read of the gateway, and the kind of account
  // used last on each (ADR 0060)
  session: SessionState(
    signInMethods: s.session.signInMethods,
    localMode: s.session.localMode,
    lastKind: s.session.lastKind,
  ),
  device: s.device.copyWith(
    locked: false,
    lockError: null,
    stepUp: null,
    needPassword: false,
    passwordRefused: false,
    devices: const IListConst([]),
    userDevices: const IMapConst({}),
  ),
);
