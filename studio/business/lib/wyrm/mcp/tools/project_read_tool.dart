import 'package:models/mcp_tool_id.dart';

import '../../decode/mcp_args.dart';
import '../document_reader.dart';
import '../project_texts.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_project_read`: one document of a project in parts
/// ([DocumentReader]).
final class ProjectReadTool extends StudioTool {
  ProjectReadTool();

  final _documents = DocumentReader();

  @override
  McpToolId get id => .projectRead;

  @override
  String get title => 'Studio: read a document of a project';

  @override
  String get description =>
      "One document of a view project, in parts: a page's document (`page`), "
      'an HTML file (`file`), or the manifest (neither). `text` holds the '
      'bytes `from` to `to` of `size`. While there is more, `next` is what '
      '`from` must be in the next call. The last part has `base`, the hash a '
      'draft needs to change the document. `stale` means the document '
      'changed meanwhile: read it again from the start.';

  @override
  Map<String, Object?> input(StudioContract contract) => {
    'type': 'object',
    'additionalProperties': false,
    'properties': {
      for (final name in const ['project', 'page'])
        name: {'type': 'string', 'pattern': idPattern.pattern},
      'file': {'type': 'string', 'maxLength': 64},
      'from': {'type': 'integer', 'minimum': 0},
    },
    'required': ['project'],
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final ask = DocumentAsk.of(call.args);
    final part = _documents.read(
      await projectTexts(call.state, call.deps, ask.project),
      ask,
      reader: call.client.id,
      there: call.studioMcp.clients.map((c) => c.id),
    );
    return ToolJson({
      'project': ask.project,
      'page': ?ask.page,
      'file': ?ask.file,
      ...part.json,
    });
  }
}
