import 'package:freezed_annotation/freezed_annotation.dart';

import 'mcp_refusal.dart';
import 'mcp_tool_id.dart';

part 'mcp_call.freezed.dart';

/// One call of a tool of Studio's MCP server, as the dialog lists it.
@freezed
abstract class McpCall with _$McpCall {
  const factory McpCall({
    required McpToolId tool,

    /// When it was answered (UTC).
    required DateTime at,

    /// The project it named.
    String? project,

    /// Why it was refused; null: it was answered.
    McpRefusal? refusal,
  }) = _McpCall;
}
