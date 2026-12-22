import 'package:models/view_share.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Picks the port the shared views are served on (ADR 0057). Kept in
/// Studio's settings; a server that runs moves there at once. A port no
/// person may pick (`ViewShare.portAllowed`) changes nothing.
class SetViewSharePortAction extends Action {
  SetViewSharePortAction(this.port);

  final int port;

  /// The key of the setting in Studio's settings.
  static const key = 'viewsSharePort';

  @override
  Future<AppState?> reduce() async {
    if (!ViewShare.portAllowed(port)) {
      return null;
    }
    await deps.settings.put(key, port);
    await deps.viewerShare.setPort(port);
    return state.copyWith.views(
      share: state.views.share.copyWith(portSetting: port),
    );
  }
}
