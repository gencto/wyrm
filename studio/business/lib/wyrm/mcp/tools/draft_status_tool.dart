import 'package:models/mcp_tool_id.dart';

import '../../decode/mcp_args.dart';
import '../draft_answers.dart';
import '../own_drafts.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_draft_status`: what became of the drafts of this client.
final class DraftStatusTool extends StudioTool {
  const DraftStatusTool();

  @override
  McpToolId get id => .draftStatus;

  @override
  String get title => 'Studio: what became of a draft';

  @override
  String get description =>
      'Where the drafts this client proposed stand, the newest first, or the '
      'one named by `id`: `waiting`, `accepted` or `declined`, and in `said` '
      'what the person answered. An accepted page is in its project, not '
      'published. An accepted flow is open in the flow editor '
      '(`opened_in_editor`), not deployed: the person presses Deploy. The '
      'person may take an accepted draft back, and it waits again. Drafts '
      'are kept for 7 days. Ask when the person says that they answered, '
      'not in a loop.';

  @override
  Map<String, Object?> input(StudioContract contract) => {
    'type': 'object',
    'additionalProperties': false,
    'properties': {
      'id': {'type': 'string', 'pattern': draftIdPattern.pattern},
    },
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final id = call.args.textOr('id', like: draftIdPattern);
    return ToolJson({
      'drafts': [
        for (final d in id == null ? call.ownDrafts : [call.ownDraft(id)])
          draftSaid(d),
      ],
    });
  }
}
