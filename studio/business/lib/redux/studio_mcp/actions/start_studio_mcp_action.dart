import '../../../wyrm/mcp/studio_host.dart';
import '../../../wyrm/mcp/studio_mcp.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'set_studio_mcp_enabled_action.dart';

/// Studio runs on a desktop and its window is up: its MCP server
/// (ADR 0079) is offered, and listens when the person had turned it on.
class StartStudioMcpAction extends Action {
  StartStudioMcpAction(this.host, {this.port = StudioMcp.usualPort});

  final StudioHost host;

  /// The port it tries first; a test asks for any free one (0).
  final int port;

  @override
  Future<AppState?> reduce() async {
    await deps.studioMcp.attach(host, port: port);
    final on =
        await deps.settings.get<bool>(SetStudioMcpEnabledAction.key) ?? false;
    if (on) {
      await deps.studioMcp.setOn(on: true);
    }
    return state.copyWith.studioMcp(offered: true, enabled: on);
  }
}
