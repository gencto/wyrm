import 'package:logging/logging.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Reads again what this Studio is to the gateway in use (ADR 0078): what
/// the gateway serves, and for an administrator the record as the gateway
/// has it now (another admin may have disabled or removed it). Nobody
/// asked for it by itself, so a failure stays in the log.
class RetrieveViewerServerAction extends Action {
  static final _log = Logger('studio.viewer');

  @override
  Future<AppState?> reduce() async {
    await deps.viewerShare.refresh();
    final viewers = deps.session?.viewers;
    if (viewers == null || !site.isAdmin || state.views.share.record == null) {
      return null;
    }
    try {
      await deps.viewerShare.saw(await viewers.list());
    } on WyrmException catch (e) {
      _log.warning('the viewer servers: ${e.code ?? e.status}');
    }
    return null;
  }
}
