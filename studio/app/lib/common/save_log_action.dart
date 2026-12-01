import 'dart:convert';
import 'dart:io';

import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/problems/actions/show_notice_action.dart';
import 'package:business/wyrm/mappers/log_line_mapper.dart';
import 'package:file_picker/file_picker.dart';
import 'package:logging/logging.dart';
import 'package:models/file_write_fault.dart';
import 'package:models/system_notice.dart';

/// `Save as .log` of System's Log tab: the lines the log box shows, one
/// record per line, to a file the user picks (`wyrm-<site>-<time>.log`);
/// a toast says where, or why it could not be saved. Nothing when the box
/// shows no line, or the user leaves the picker.
///
/// In `app`: the file picker is a plugin of the app, not of `business`.
class SaveLogAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final lines = shownLog;
    if (lines.isEmpty) {
      return null;
    }
    final Uri? saved;
    try {
      // The picker writes the bytes itself (file_picker 12+).
      saved = await FilePicker.saveFile(
        fileName: logFileName(site.viewed ?? 'site', DateTime.now()),
        bytes: utf8.encode('${logText(lines)}\n'),
        mimeType: 'text/plain',
      );
    } on Object catch (e, st) {
      // The system's own text is for the log; the toast says why, typed.
      _log.warning('the log was not saved', e, st);
      await dispatchAndWait(
        ShowNoticeAction.system(SystemNotice.logNotSaved(writeFaultOf(e))),
      );
      return null;
    }
    if (saved == null) {
      return null;
    }
    final notice = SystemNotice.logSaved(
      saved.isScheme('file') ? saved.toFilePath() : '$saved',
    );
    await dispatchAndWait(ShowNoticeAction.system(notice));
    return null;
  }
}

final _log = Logger('SaveLog');

/// Why a write on this computer failed, from what the system threw: a full
/// disk (`ENOSPC` 28, Windows 112) or a refusal (`EACCES` 13, `EPERM` 1,
/// Windows 5); anything else is [FileWriteFault.failed].
FileWriteFault writeFaultOf(Object e) => switch (e) {
  FileSystemException(osError: OSError(errorCode: 28 || 112)) =>
    FileWriteFault.noRoom,
  FileSystemException(osError: OSError(errorCode: 1 || 5 || 13)) =>
    FileWriteFault.noAccess,
  _ => FileWriteFault.failed,
};
