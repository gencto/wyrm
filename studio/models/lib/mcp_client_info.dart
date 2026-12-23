import 'package:freezed_annotation/freezed_annotation.dart';

part 'mcp_client_info.freezed.dart';

/// A client of Studio's MCP server (ADR 0079) as the dialog lists it. Its
/// token is not here: Studio keeps only the token's hash.
@freezed
abstract class McpClientInfo with _$McpClientInfo {
  const factory McpClientInfo({
    required String id,
    required String name,

    /// When it was added (UTC).
    required DateTime added,

    /// When it last sent a request; null: never.
    DateTime? lastUsed,

    /// It may take pictures of pages, which show live values.
    @Default(false) bool maySee,
  }) = _McpClientInfo;
}
