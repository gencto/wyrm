import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';
import 'package:models/mcp_call.dart';
import 'package:models/mcp_client_info.dart';

part 'studio_mcp_state.freezed.dart';

/// Studio's own MCP server on this computer (ADR 0079).
@freezed
abstract class StudioMcpState with _$StudioMcpState {
  const factory StudioMcpState({
    /// The person turned it on.
    @Default(false) bool enabled,

    /// The loopback port it listens on; null: it does not.
    int? port,

    /// This Studio can run it: a desktop program, not a page of a browser.
    @Default(false) bool offered,

    /// Its usual port was taken: it listens on another one.
    @Default(false) bool moved,

    /// It is on and no port could be opened.
    @Default(false) bool fault,

    /// The clients that hold a token, the first one added first.
    @Default(IListConst([])) IList<McpClientInfo> clients,

    /// The last calls of each client (by its id), the newest first; in
    /// memory only.
    @Default(IMapConst({})) IMap<String, IList<McpCall>> calls,
  }) = _StudioMcpState;
}
