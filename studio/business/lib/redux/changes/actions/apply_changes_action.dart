import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/action_answer.dart';
import 'package:models/answered_action.dart';
import 'package:models/apply_refusal.dart';
import 'package:models/call_refusal.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/calls.dart';
import '../../../wyrm/decode/action_answer.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../../nodes/actions/invoke_node_action.dart';
import '../../nodes/actions/retrieve_details_action.dart';

/// Applies the staged changes the user has the level for, in the order they
/// were staged, each with the user's own rights: a `set` of the key, or an
/// `invoke` of its action. A change that needs a level the user lacks stays
/// staged for an admin (the review drawer's `Ask an admin for <m>`).
///
/// It stops at the first refusal: what was applied leaves the list, the
/// refused change and the ones after it stay, and the broker's message is
/// kept in `changes.message` for the review panel. An action that answers
/// `{success: false, message}` is refused the same way, in its own words:
/// it has no status, and its answer is not kept. The meta of every key an
/// applied change touched is read again, so the points table shows the new
/// `cfg`. What an applied action answered is kept where a run-now action
/// keeps its answer (`nodes.answers`), so the Explorer shows it under the
/// action; the actions whose answer says something ([answerSays]) are
/// listed in `changes.answered`, for the review drawer's `Show`.
class ApplyChangesAction extends Action with WaitingAction {
  @override
  Future<AppState?> reduce() async {
    final api = deps.wyrm;
    final done = <String>{};
    final touched = <String>{};
    final answers = <String, ActionAnswer>{};
    final answered = <AnsweredAction>[];
    ApplyRefusal? refusal;
    for (final id in changes.view) {
      final c = changes.table[id];
      // a change the user's grants do not reach is not sent (none is,
      // before `/api/me` is read)
      if (c == null || !site.can(c.level, c.key)) {
        continue;
      }
      try {
        if (c.action case final action?) {
          final rows = await api
              .invoke(c.key, action, Value.from(c.args.unlock))
              .toList();
          // The action's own "no" (`{success: false, message}`): not
          // applied, as a run-now action shows it as an error.
          if (declinedOf(rows, c.key, action) case final no?) {
            refusal = ApplyRefusal.said(
              key: c.key,
              action: action,
              message: no.message ?? '',
            );
            break;
          }
          answers[InvokeNodeAction.resultId(c.key, action)] = actionAnswerOf(
            rows,
          );
          if (answerSays(rows)) {
            answered.add(AnsweredAction(key: c.key, action: action));
          }
        } else {
          await api.set(c.key, Value.from(c.value));
        }
        done.add(id);
        touched.add(c.key);
      } on WyrmException catch (e) {
        refusal = ApplyRefusal.refused(
          CallRefusal(status: e.status, message: e.message, key: c.key),
        );
        break;
      }
    }
    // What was applied leaves the list at once, shown; then the keys it
    // touched are read again, and this action ends with that read.
    dispatchSync(_Applied(done, refusal, answers, answered.lock));
    if (touched.isNotEmpty) {
      await dispatchAndWait(
        RetrieveDetailsAction(touched.toList(), force: true),
      );
    }
    return null;
  }
}

/// The list as an apply leaves it: the [done] changes gone, the broker's
/// [message] for the first refused one kept, the [answers] of the applied
/// actions, and those of them that said something ([answered]). The review
/// stays open for a refusal and for an answer to show, though nothing is
/// staged anymore: `Review and apply` cannot open it then.
class _Applied extends Action {
  _Applied(this.done, this.message, this.answers, this.answered);

  final Set<String> done;
  final ApplyRefusal? message;
  final Map<String, ActionAnswer> answers;
  final IList<AnsweredAction> answered;

  @override
  AppState reduce() {
    final left = changes.view.removeWhere(done.contains);
    return state.copyWith
        .changes(
          table: changes.table.removeWhere((k, _) => done.contains(k)),
          view: left,
          message: message,
          answered: answered,
          open:
              message != null ||
              answered.isNotEmpty ||
              (changes.open && left.isNotEmpty),
        )
        .copyWith
        .nodes(answers: state.nodes.answers.addMap(answers));
  }
}
