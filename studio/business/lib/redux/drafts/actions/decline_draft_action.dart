import 'package:async_redux/async_redux.dart';
import 'package:models/draft_state.dart';

import '../../app_state.dart';
import '../../common/action.dart';
import 'keep_drafts_action.dart';
import 'put_draft_action.dart';

/// The person does not want the draft [id]; [said] is their word to its
/// author, if any. Nothing else changes.
class DeclineDraftAction extends Action with WaitingAction, NonReentrant {
  DeclineDraftAction(this.id, {this.said = ''});

  final String id;
  final String said;

  /// The most characters of the word.
  static const maxSaid = 300;

  @override
  Future<AppState?> reduce() async {
    final d = drafts.byId(id, DraftState.waiting);
    if (d == null) {
      return null;
    }
    final word = String.fromCharCodes(said.trim().runes.take(maxSaid));
    dispatchSync(
      PutDraftAction(
        d.copyWith(
          state: DraftState.declined,
          said: word.isEmpty ? null : word,
        ),
      ),
    );
    await dispatchAndWait(KeepDraftsAction({id}), notify: false);
    return null;
  }
}
