import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/views_density.dart';

import '../../decode/mcp_args.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_screenshot`: a page as Studio draws it, on live values. Only
/// for a client the person gave *May see pages*.
final class ScreenshotTool extends StudioTool {
  const ScreenshotTool();

  @override
  McpToolId get id => .screenshot;

  @override
  String get title => 'Studio: a picture of a page';

  @override
  String get description =>
      'A PNG of one page of a kept project as Studio draws it, with the '
      'values of now, at most $maxPictureSide pixels a side. An artifact is '
      'drawn as its name only. It needs the switch *May see pages* that the '
      'person gives this client.';

  @override
  bool get seesPages => true;

  @override
  Map<String, Object?> input(StudioContract contract) => {
    'type': 'object',
    'additionalProperties': false,
    'properties': {
      for (final name in const ['project', 'page'])
        name: {'type': 'string', 'pattern': idPattern.pattern},
      'density': {
        'type': 'string',
        'enum': [for (final d in ViewsDensity.values) d.name],
      },
    },
    'required': ['project', 'page'],
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final args = call.args;
    final png = await call.host.picture(
      args.text('project', like: idPattern),
      args.text('page', like: idPattern),
      args.choice('density', ViewsDensity.values, (d) => d.name) ??
          ViewsDensity.desktop,
    );
    if (png == null) {
      throw const ToolRefused(
        McpRefusal.notFound,
        'There is no such project or page.',
      );
    }
    return ToolPicture(png);
  }
}
