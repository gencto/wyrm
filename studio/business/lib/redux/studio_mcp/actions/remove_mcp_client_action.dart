import '../../app_state.dart';
import '../../common/action.dart';

/// Removes the client [id] of Studio's MCP server: its token is refused
/// from now on and its sessions end.
class RemoveMcpClientAction extends Action {
  RemoveMcpClientAction(this.id);

  final String id;

  @override
  Future<AppState?> reduce() async {
    await deps.studioMcp.remove(id);
    return state.copyWith.studioMcp(calls: studioMcp.calls.remove(id));
  }
}
