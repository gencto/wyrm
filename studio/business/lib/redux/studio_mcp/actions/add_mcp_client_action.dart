import '../../app_state.dart';
import '../../common/action.dart';

/// Adds a client of Studio's MCP server. Its [token] is read from this
/// action once it is done, and is nowhere else: not in the state, not in
/// the settings, not in a log.
class AddMcpClientAction extends Action with WaitingAction {
  AddMcpClientAction(this.name);

  final String name;

  /// The token of the new client; null: there are as many as may be.
  String? token;

  @override
  Future<AppState?> reduce() async {
    token = await deps.studioMcp.add(name.trim());
    return null;
  }
}
