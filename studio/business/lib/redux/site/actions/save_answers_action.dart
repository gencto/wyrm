import '../../../wyrm/answers.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Keeps what the screens show of the site on screen in the answer cache
/// (docs/design/specs/offline.md §3), in memory and, with a record, on
/// disk: every 30 s while a session is open, when the gateway socket is
/// lost and when another site is viewed. Changes no state.
class SaveAnswersAction extends Action {
  @override
  AppState? reduce() {
    final viewed = site.viewed;
    if (viewed == null || deps.session == null) {
      return null;
    }
    deps.answerCache.keep(
      siteAnswersOf(state, viewed, deps.clock()),
      choices: site.choices,
    );
    return null;
  }
}
