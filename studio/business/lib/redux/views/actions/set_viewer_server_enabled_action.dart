import 'package:wyrm_client/wyrm_client.dart';

import '../../../wyrm/failures.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// Enables or disables this Studio's record at the gateway (ADR 0078), for
/// an administrator. Disabled, the views are served with Studio's own
/// certificate again and the gateway counts every viewer at this
/// computer's address.
class SetViewerServerEnabledAction extends Action with WaitingAction {
  SetViewerServerEnabledAction({required this.enabled});

  final bool enabled;

  @override
  Future<AppState?> reduce() async {
    final record = state.views.share.record;
    final session = deps.session;
    if (record == null || session == null) {
      return null;
    }
    try {
      await session.viewers.setEnabled(
        record.id,
        record.name,
        enabled: enabled,
      );
    } on WyrmException catch (e) {
      throw StudioException.refused(
        e,
        call: const .deed(.changeViewer),
        thing: record.name,
        write: true,
      );
    }
    await deps.viewerShare.setEnabled(enabled: enabled);
    return null;
  }
}
