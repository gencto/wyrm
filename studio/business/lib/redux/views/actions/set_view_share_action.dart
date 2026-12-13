import '../../app_state.dart';
import '../../common/action.dart';

/// Switches *Share views* (ADR 0057): Studio's published views in a
/// browser, each viewer with a log-in of their own. Kept in Studio's
/// settings; the server follows it while somebody is logged in.
class SetViewShareAction extends Action {
  SetViewShareAction({required this.on});

  final bool on;

  /// The key of the setting in Studio's settings.
  static const key = 'viewsShare';

  @override
  Future<AppState?> reduce() async {
    await deps.settings.put(key, on);
    await deps.viewerShare.setOn(on: on);
    return state.copyWith.views(share: state.views.share.copyWith(on: on));
  }
}
