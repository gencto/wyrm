import '../../../wyrm/session.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Open in browser* on a published project (ADR 0057): the system
/// browser opens the project on this computer and carries on Studio's own
/// session, handed over by a one-time code, so nobody logs in again.
/// Nothing happens while the views are not shared, the project is not
/// published, or nobody is logged in. Changes no state.
class OpenViewInBrowserAction extends Action {
  OpenViewInBrowserAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    final entry = state.views.projects.where((p) => p.id == id).firstOrNull;
    final held = switch (deps.session) {
      final session? => handoffOf(session)?.held,
      null => null,
    };
    if (entry == null ||
        entry.published == null ||
        entry.withdrawn ||
        held == null) {
      return null;
    }
    // Never the link itself: it would stand among the arguments of the
    // browser's process, which other users of the computer can read.
    if (deps.viewerShare.openPage(id, held) case final page?) {
      await deps.webBrowser.open(page);
    }
    return null;
  }
}
