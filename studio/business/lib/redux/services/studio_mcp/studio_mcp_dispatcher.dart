import 'package:async_redux/async_redux.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/json_value.dart';
import 'package:models/mcp_call.dart';
import 'package:models/mcp_client_info.dart';
import 'package:models/mcp_refusal.dart';

import '../../../dependencies.dart';
import '../../../wyrm/decode/mcp_args.dart';
import '../../../wyrm/mcp/studio_tool.dart';
import '../../app_state.dart';
import '../../studio_mcp/actions/note_mcp_call_action.dart';
import '../../studio_mcp/actions/show_mcp_clients_action.dart';
import '../../studio_mcp/actions/show_studio_mcp_action.dart';
import 'studio_mcp.dart';

/// Puts the server's state into the slice and runs the calls of its tools
/// on the store, for the person who is logged in (ADR 0079).
class StudioMcpDispatcher implements StudioMcpServiceListener {
  StudioMcpDispatcher({required this._store});

  final Store<AppState> _store;

  /// A service's listener does not wait (studio-rules §1).
  @override
  void onServer({required bool moved, required bool fault, int? port}) =>
      _store.dispatch(
        ShowStudioMcpAction(port: port, moved: moved, fault: fault),
      );

  @override
  void onClients(List<McpClientInfo> clients) =>
      _store.dispatch(ShowMcpClientsAction(clients.lock));

  @override
  Future<ToolAnswer> onCall(
    McpClientInfo client,
    StudioTool tool,
    JsonMap args,
    McpTurn turn,
  ) async {
    final answer = await _run(client, tool, args, turn);
    final deps = _store.dependencies! as AppDependencies;
    _store.dispatchSync(
      NoteMcpCallAction(
        client.id,
        McpCall(
          tool: tool.id,
          at: deps.clock().toUtc(),
          project: projectNamed(args),
          refusal: switch (answer) {
            // the client was told so, whatever came of it
            _ when turn.over => McpRefusal.failed,
            ToolRefused(:final why) => why,
            ToolJson() || ToolPicture() => null,
          },
        ),
      ),
    );
    return answer;
  }

  Future<ToolAnswer> _run(
    McpClientInfo client,
    StudioTool tool,
    JsonMap args,
    McpTurn turn,
  ) async {
    final deps = _store.dependencies! as AppDependencies;
    final host = deps.studioMcp.host;
    if (host == null) {
      return const ToolRefused(McpRefusal.failed, 'Studio is not ready.');
    }
    if (_closed(tool) case final refused?) {
      return refused;
    }
    if (tool.seesPages && !client.maySee) {
      return const ToolRefused(
        McpRefusal.notAllowed,
        'The person has not allowed this client to see pages: the switch '
        '*May see pages* in System, Studio for Claude.',
      );
    }
    final contract = deps.studioMcp.contract;
    try {
      final answer = await tool.run(
        ToolCall(
          store: _store,
          host: host,
          contract: contract,
          client: client,
          args: McpArgs.of(args, argumentNames(tool.input(contract))),
          turn: turn,
        ),
      );
      // locked, or somebody logged out, while it ran: what it read is not
      // for the client any more
      return _closed(tool) ?? answer;
    } on ToolRefused catch (refused) {
      return _closed(tool) ?? refused;
    } on Object catch (e) {
      deps.studioMcp.logger.warning('${tool.id.wire}: ${e.runtimeType}');
      return const ToolRefused(McpRefusal.failed, 'Studio could not do it.');
    }
  }

  /// The refusal of [tool] while nobody is there to act for; null when it
  /// may run.
  ToolRefused? _closed(StudioTool tool) {
    if (tool.whileClosed) {
      return null;
    }
    final state = _store.state;
    if (!SelectSession(state).isAvailable) {
      return const ToolRefused(
        McpRefusal.loggedOut,
        'Nobody is logged in to Studio.',
      );
    }
    return SelectDevice(state).locked
        ? const ToolRefused(
            McpRefusal.locked,
            'Studio is locked. The person unlocks it.',
          )
        : null;
  }
}
