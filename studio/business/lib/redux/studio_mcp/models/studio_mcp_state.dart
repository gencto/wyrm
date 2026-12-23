import 'package:freezed_annotation/freezed_annotation.dart';

part 'studio_mcp_state.freezed.dart';

/// Studio's own MCP server on this computer (ADR 0079).
@freezed
abstract class StudioMcpState with _$StudioMcpState {
  const factory StudioMcpState({
    /// The person turned it on.
    @Default(false) bool enabled,

    /// The loopback port it listens on; null: it does not.
    int? port,
  }) = _StudioMcpState;
}
