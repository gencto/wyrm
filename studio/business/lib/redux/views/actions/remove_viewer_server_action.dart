import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Removes this Studio's record from the gateway (ADR 0078), for an
/// administrator, then its key and certificate from this computer. A
/// record the gateway has no more is only forgotten here.
class RemoveViewerServerAction extends Action with WaitingAction {
  @override
  Future<AppState?> reduce() async {
    final record = state.views.share.record;
    final session = deps.session;
    if (record == null || session == null) {
      return null;
    }
    try {
      await session.viewers.remove(record.id, record.name);
    } on WyrmException catch (e) {
      if (e.status != StatusCode.of(Status.notFound)) {
        throw StudioException.refused(
          e,
          call: const .deed(.changeViewer),
          thing: record.name,
          write: true,
        );
      }
    }
    await deps.viewerShare.forget();
    return null;
  }
}
