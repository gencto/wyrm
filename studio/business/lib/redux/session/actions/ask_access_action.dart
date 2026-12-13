import 'package:models/answer_fault.dart';
import 'package:models/error_hint.dart';
import 'package:models/error_kind.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// *Ask for access* on the no-role screen (`POST /api/access-request`,
/// company-signin.md §1): [message] goes to the administrators, the
/// request shows as asked (`session.access`), and the answer is followed
/// (`AccessWatchService`, `FollowAccessAction`). Also *Ask again* after a
/// decline or an old request.
class AskAccessAction extends Action with WaitingAction {
  AskAccessAction(this.message);

  /// What the administrators read; the gateway takes 500 characters.
  final String message;

  @override
  Future<AppState?> reduce() async {
    final roleless = deps.roleless;
    if (roleless == null) {
      return null;
    }
    final AccessAsk asked;
    try {
      await roleless.askAccess(message.trim());
      asked = await roleless.accessAsk();
    } on WyrmException catch (e) {
      throw StudioException.refused(
        e,
        call: const .deed(.logIn),
        thing: roleless.base.text,
        write: true,
      );
    } on Object catch (e) {
      throw StudioException.hinted(
        ErrorKind.reach,
        // what was thrown may say the URL it was asked on: its type only
        ErrorHint.noAnswer(AnswerFault.failed('${e.runtimeType}')),
        call: const .deed(.logIn),
        thing: roleless.base.text,
      );
    }
    if (!identical(deps.roleless, roleless)) {
      return null;
    }
    // Followed again when that ended on a decline or on reads that failed.
    deps.accessWatch.watch(roleless);
    return state.copyWith.session(access: asked, accessFailed: false);
  }
}
