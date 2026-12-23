import '../../app_state.dart';
import '../../common/action.dart';

/// Where Studio's MCP server listens now, or why it does not.
class ShowStudioMcpAction extends Action {
  ShowStudioMcpAction({required this.moved, required this.fault, this.port});

  final int? port;
  final bool moved;
  final bool fault;

  @override
  AppState reduce() =>
      state.copyWith.studioMcp(port: port, moved: moved, fault: fault);
}
