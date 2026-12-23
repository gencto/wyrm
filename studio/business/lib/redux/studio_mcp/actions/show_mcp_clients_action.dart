import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/mcp_client_info.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// The clients of Studio's MCP server as they are now.
class ShowMcpClientsAction extends Action {
  ShowMcpClientsAction(this.clients);

  final IList<McpClientInfo> clients;

  @override
  AppState? reduce() => clients == studioMcp.clients
      ? null
      : state.copyWith.studioMcp(clients: clients);
}
