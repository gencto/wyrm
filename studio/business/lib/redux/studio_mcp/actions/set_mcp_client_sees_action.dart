import '../../app_state.dart';
import '../../common/action.dart';

/// *May see pages* of the client [id] of Studio's MCP server: pictures of
/// pages, which show live values.
class SetMcpClientSeesAction extends Action {
  SetMcpClientSeesAction(this.id, {required this.on});

  final String id;
  final bool on;

  @override
  Future<AppState?> reduce() async {
    await deps.studioMcp.setMaySee(id, on: on);
    return null;
  }
}
