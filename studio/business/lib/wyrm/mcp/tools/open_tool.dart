import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/workspace.dart';

import '../../../redux/app_state.dart';
import '../../decode/mcp_args.dart';
import '../places.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_open`: shows a workspace, a node, a project or a flow in the
/// main window. Refused while the person would lose something by it.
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
      '(with `page` for one of its pages), or a dataflow. Give one of them. '
      'Refused with `busy` while the person has unsaved changes or a dialog '
      'open: then ask the person.';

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
    },
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final place = placeOf(call.args);
    await checkPlace(call, call.deps, place);
    if (call.host.dialogOpen || holdsUnsaved(call.state)) {
      throw const ToolRefused(
        McpRefusal.busy,
        'The person has unsaved changes or a dialog open in Studio.',
      );
    }
    await call.host.open(place);
    return const ToolJson({'ok': true});
  }
}

/// An editor holds changes that leaving it would lose. The builder of
/// views keeps each edit as it is made, so only the flow editor can.
bool holdsUnsaved(AppState state) => SelectFlowEditor(state).dirty;
