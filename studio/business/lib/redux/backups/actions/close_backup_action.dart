import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../../wyrm/transfer.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Closes the backup dialog. A backup that is being made goes on in the
/// broker and stays in the list; the upload of a restore is dropped on the
/// broker (`restore_abort`), whatever came of an apply: the abort removes
/// only the uploaded file, never what a restore did. One a replace took is
/// gone already (no error), one an apply still reads goes when it ends
/// (docs/backups.md §3). After a lost answer it would else hold one of the
/// broker's two upload places for an hour (#140). A download that runs
/// goes on.
class CloseBackupAction extends Action {
  @override
  Future<AppState?> reduce() async {
    final upload = backups.upload;
    final next = state.copyWith.backups(
      stage: null,
      link: null,
      job: null,
      upload: null,
      uploadName: null,
      uploadSize: 0,
      uploaded: 0,
      check: null,
      result: null,
      staged: const IListConst([]),
    );
    if (upload != null && site.root != null) {
      await abortUpload(deps.wyrm, '${site.root}/sys/backups', upload);
    }
    return next;
  }
}
