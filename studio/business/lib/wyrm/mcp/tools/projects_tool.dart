import 'package:models/mcp_tool_id.dart';

import '../kept_projects.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_projects`: the view projects kept on this computer.
final class ProjectsTool extends StudioTool {
  const ProjectsTool();

  @override
  McpToolId get id => .projects;

  @override
  String get title => 'Studio: the view projects';

  @override
  String get description =>
      "The view projects kept in the person's Studio: id, title, "
      'description, tags, the pages and the HTML files with their sizes in '
      'bytes, the published version if there is one, and whether the draft '
      'differs from it. The texts are read with studio_project_read.';

  @override
  Map<String, Object?> input(StudioContract contract) => const {
    'type': 'object',
    'additionalProperties': false,
    'properties': <String, Object?>{},
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final kept = await keptProjects(call.state, call.deps);
    return ToolJson({
      'projects': [
        for (final p in kept)
          {
            'id': p.entry.id,
            'title': p.entry.title,
            if (p.entry.description.isNotEmpty)
              'description': p.entry.description,
            'tags': p.entry.tags.unlock,
            'home': ?p.manifest?.home,
            'pages': [
              for (final page in p.pages)
                {
                  'id': page.id,
                  'title': page.title,
                  'file': ?page.artifact?.file,
                  'bytes': p.bytesOf(page.doc),
                },
            ],
            'files': [
              for (final f in p.files) {'file': f, 'bytes': p.bytesOf(f)},
            ],
            // the manifest does not read: only its text can be read
            if (p.manifest == null) 'unreadable': true,
            'published': ?p.entry.published?.number,
            'draft_changed': p.entry.draftChanged,
            'in_builder': call.viewEditor.project == p.entry.id,
          },
      ],
    });
  }
}
