import '../../app_state.dart';
import '../../common/action.dart';

/// *Open the browser again* while a browser sign-in waits: the same
/// address, the same attempt.
class OpenSsoAgainAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final url = state.ssoAttempt.url;
    if (deps.sso != null && url != null) {
      await deps.webBrowser.open(Uri.parse(url));
    }
    return null;
  }
}
