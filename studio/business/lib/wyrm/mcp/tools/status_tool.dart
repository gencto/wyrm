import 'package:models/mcp_tool_id.dart';

import '../../discovery.dart' show studioRelease;
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_status`: the one tool that answers while Studio is locked or
/// logged out. It then says that, and nothing of the site or the screen.
final class StatusTool extends StudioTool {
  const StatusTool();

  @override
  McpToolId get id => .status;

  @override
  String get title => 'Studio: what it shows';

  @override
  String get description =>
      'The version of WYRM Studio, whether somebody is logged in and Studio '
      'is unlocked, and then the site, the user, and what the main window '
      'shows. `can` says which of the optional tools this client may use.';

  @override
  Map<String, Object?> input(StudioContract contract) => const {
    'type': 'object',
    'additionalProperties': false,
    'properties': <String, Object?>{},
  };

  @override
  bool get whileClosed => true;

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final open = call.session.isAvailable && !call.device.locked;
    final screen = call.host.screen;
    final builder = call.viewEditor.project;
    return ToolJson({
      'version': studioRelease,
      'logged_in': call.session.isAvailable,
      'locked': call.device.locked,
      if (open) ...{
        'site': call.site.viewed,
        'gateway_site': call.site.name,
        'user': call.site.userName,
        'screen': screen.wire,
        'workspace': call.host.workspace.name,
        if (screen == StudioScreen.view) ...{
          'project': call.views.keptOnScreen?.id,
          'page': call.views.stack.lastOrNull?.page,
        },
        if (screen == StudioScreen.viewEditor) ...{
          'project': builder,
          'page': call.viewEditor.page,
        },
        if (screen == StudioScreen.flowEditor) 'flow': call.flowEditor.root?.id,
        'dialog_open': call.host.dialogOpen,
        'unsaved': call.flowEditor.dirty,
        'can': {'see_pages': call.client.maySee},
      },
    });
  }
}
