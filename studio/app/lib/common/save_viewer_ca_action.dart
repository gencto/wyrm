import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/problems/actions/show_notice_action.dart';
import 'package:business/wyrm/views/viewer_tls.dart';
import 'package:file_picker/file_picker.dart';
import 'package:flutter/foundation.dart';
import 'package:logging/logging.dart';
import 'package:models/system_notice.dart';

import 'save_log_action.dart';

/// *Save the CA certificate…* of *Viewer server…* (ADR 0078): the site CA
/// the viewers' computers are to trust, as a file the user picks
/// (`wyrm-<site>-ca.crt`, PEM); a toast says where, or why it could not be
/// saved.
///
/// In `app`: the file picker is a plugin of the app, not of `business`.
class SaveViewerCaAction extends Action {
  static final _log = Logger('SaveViewerCa');

  @override
  Future<AppState?> reduce() async {
    final ca = deps.viewerShare.siteCa;
    if (ca == null) {
      return null;
    }
    final SystemNotice notice;
    try {
      final saved = await FilePicker.saveFile(
        fileName: 'wyrm-${site.name ?? 'site'}-ca.crt',
        bytes: Uint8List.fromList(pemText('CERTIFICATE', ca).codeUnits),
        mimeType: 'application/x-x509-ca-cert',
      );
      if (saved == null) {
        return null;
      }
      notice = SystemNotice.caSaved(
        saved.isScheme('file') ? saved.toFilePath() : '$saved',
      );
    } on Object catch (e, st) {
      // The system's own text is for the log; the toast says why, typed.
      _log.warning('the CA certificate was not saved', e, st);
      await dispatchAndWait(
        ShowNoticeAction.system(SystemNotice.caNotSaved(writeFaultOf(e))),
      );
      return null;
    }
    await dispatchAndWait(ShowNoticeAction.system(notice));
    return null;
  }
}
