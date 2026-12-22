import 'dart:convert';

import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/problems/actions/show_notice_action.dart';
import 'package:business/wyrm/decode/action_answer.dart';
import 'package:logging/logging.dart';

import 'files.dart';
import 'save_log_action.dart' show writeFaultOf;

/// `Save as…` of the result Explorer shows under a node's actions: the
/// answer on screen as JSON ([answerFileText]: the rows as they came, one
/// row as that value, several as an array; an exported document as it is,
/// so `import` takes the file) into a folder the user picks ([folderTitle]
/// names the picker), as `<node>-<action>.json`; a file of that name is
/// never replaced ([saveInto]). A toast says where it went, or why it
/// could not be written. Nothing when no answer is shown, or the user
/// leaves the picker.
///
/// In `app`: the file picker is a plugin of the app, not of `business`.
class SaveAnswerAction extends Action {
  SaveAnswerAction({required this.folderTitle});

  final String folderTitle;

  @override
  Future<AppState?> reduce() async {
    final shown = explorer.answer;
    if (shown == null) {
      return null;
    }
    SavingFile? file;
    try {
      file = await saveInto(
        '${shown.key.split('/').last}-${shown.action}.json',
        fallback: 'answer.json',
        dialogTitle: folderTitle,
      );
      if (file == null) {
        return null;
      }
      await file.write(utf8.encode(answerFileText(shown.answer)));
      await file.commit();
    } on Object catch (e, st) {
      // The system's own text is for the log; the toast says why, typed.
      _log.warning('the answer was not saved', e, st);
      await file?.discard();
      await dispatchAndWait(
        ShowNoticeAction(.answerNotSaved, fault: writeFaultOf(e)),
      );
      return null;
    }
    await dispatchAndWait(ShowNoticeAction(.answerSaved, path: file.path));
    return null;
  }
}

final _log = Logger('SaveAnswer');
