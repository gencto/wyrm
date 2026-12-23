import 'package:async_redux/async_redux.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Switches *Studio for Claude* (ADR 0079): Studio's own MCP server on
/// this computer. Kept in Studio's settings.
class SetStudioMcpEnabledAction extends Action with Sequential {
  SetStudioMcpEnabledAction({required this.on});

  final bool on;

  /// The key of the setting in Studio's settings.
  static const key = 'studioMcp';

  @override
  Future<AppState?> reduce() async {
    await deps.settings.put(key, on);
    await deps.studioMcp.setOn(on: on);
    return state.copyWith.studioMcp(enabled: on);
  }
}
