import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/mcp_call.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Adds [call] to the calls of the client [id]: the last [kept], in memory
/// only, for the dialog.
class NoteMcpCallAction extends Action {
  NoteMcpCallAction(this.id, this.call);

  final String id;
  final McpCall call;

  static const kept = 100;

  @override
  AppState? reduce() {
    if (!studioMcp.clients.any((c) => c.id == id)) {
      return null;
    }
    final had = studioMcp.calls[id] ?? const IListConst<McpCall>([]);
    return state.copyWith.studioMcp(
      calls: studioMcp.calls.add(id, [call, ...had.take(kept - 1)].lock),
    );
  }
}
