import '../../app_state.dart';
import '../../common/action.dart';

/// Switches *Open to the network* (ADR 0057 decision 4): on, other
/// computers open the shared views over HTTPS with Studio's own
/// certificate; off, this computer only. Kept in Studio's settings.
class SetViewShareNetworkAction extends Action {
  SetViewShareNetworkAction({required this.on});

  final bool on;

  /// The key of the setting in Studio's settings.
  static const key = 'viewsShareNetwork';

  @override
  Future<AppState?> reduce() async {
    await deps.settings.put(key, on);
    await deps.viewerShare.setNetwork(on: on);
    return state.copyWith.views(share: state.views.share.copyWith(network: on));
  }
}
