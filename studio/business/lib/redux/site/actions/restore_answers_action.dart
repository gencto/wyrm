import '../../../dependencies.dart';
import '../../../wyrm/answers.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Shows what the answer cache kept of [target] where the state holds
/// nothing of it yet, marked stale until the site answers
/// (docs/design/specs/offline.md §3): after a site switch, before the
/// reads (a log in uses [applied] on the state it makes).
class RestoreAnswersAction extends Action {
  RestoreAnswersAction(this.target);

  final String target;

  @override
  AppState? reduce() {
    final next = applied(deps, state, target);
    return identical(next, state) ? null : next;
  }

  /// [s] with what [deps]' answer cache kept of [target], and the sites the
  /// switcher offered while [s] has none; [s] itself when nothing is kept.
  /// The branches that were open are listed again.
  static AppState applied(AppDependencies deps, AppState s, String target) {
    final cache = deps.answerCache;
    final kept = cache.take(target);
    // the sites the switcher offered, until it reads them itself
    final base = s.site.choices.isEmpty && cache.choices.isNotEmpty
        ? s.copyWith.site(choices: cache.choices)
        : s;
    if (kept == null) {
      return base;
    }
    final next = withAnswers(base, kept);
    if (next.nodes.expanded != s.nodes.expanded) {
      next.nodes.expanded.forEach(deps.treeWatch.open);
    }
    return next;
  }
}
