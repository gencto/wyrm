import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/workspace.dart';

import '../../../redux/app_state.dart';
import '../../decode/mcp_args.dart';
import '../own_drafts.dart';
import '../places.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_open`: shows a workspace, a node, a project, a flow or a draft
/// of this client in the main window. Refused while the person would lose
/// something by it.
final class OpenTool extends StudioTool {
  const OpenTool();

  @override
  McpToolId get id => .open;

  @override
  String get title => 'Studio: show something in the window';

  @override
  String get description =>
      "Shows something in Studio's main window: a workspace, a node by its "
      'full key (`wy/<site>/…` of the site on screen), a view project '
      '(with `page` for one of its pages), a dataflow, or a draft this client '
      'proposed, by its id. Give one of them. '
      'Refused with `busy` while the person has unsaved changes or a dialog '
      'open, or looks at another draft in the inbox: then ask the person.';

  @override
  bool get readOnly => false;

  @override
  Map<String, Object?> input(StudioContract contract) => {
    'type': 'object',
    'additionalProperties': false,
    'properties': {
      'workspace': {
        'type': 'string',
        'enum': [for (final w in Workspace.values) w.name],
      },
      'node': {'type': 'string', 'maxLength': 512},
      for (final name in const ['project', 'page', 'flow'])
        name: {'type': 'string', 'pattern': idPattern.pattern},
      'draft': {'type': 'string', 'pattern': draftIdPattern.pattern},
    },
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final place = placeOf(call.args, drafts: true);
    await checkPlace(call, call.deps, place);
    if (place case InboxPlace(:final id)) {
      call.ownDraft(id);
    }
    if (call.host.dialogOpen || holdsUnsaved(call.state)) {
      throw const ToolRefused(
        McpRefusal.busy,
        'The person has unsaved changes or a dialog open in Studio.',
      );
    }
    keepsInbox(
      call,
      draft: switch (place) {
        InboxPlace(:final id) => id,
        _ => null,
      },
    );
    if (!call.mayAct()) {
      throw const ToolRefused(McpRefusal.failed, 'It took too long.');
    }
    await call.host.open(place, still: () => !call.turn.over);
    return const ToolJson({'ok': true});
  }
}

/// Refuses what would change the inbox under the person's hand while it is
/// on screen: they may be about to press *Accept*. Only [draft], the one
/// they look at, may be shown again.
void keepsInbox(ToolCall call, {String? draft}) {
  final on = call.state.drafts.selected;
  if (call.host.screen == StudioScreen.drafts &&
      (draft == null || on != null && on != draft)) {
    throw const ToolRefused(
      McpRefusal.busy,
      'The person looks at a draft in the inbox of Studio.',
    );
  }
}

/// An editor holds changes that leaving it would lose. The builder of
/// views keeps each edit as it is made, so only the flow editor can.
bool holdsUnsaved(AppState state) => SelectFlowEditor(state).dirty;
