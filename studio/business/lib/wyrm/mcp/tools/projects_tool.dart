import 'dart:convert';

import 'package:models/mcp_tool_id.dart';

import '../../artifacts/artifact_rules.dart' show isArtifactFile;
import '../../views/view_project.dart';
import '../../views/view_projects.dart';
import '../project_texts.dart';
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
    final out = <Object?>[];
    for (final p in projectEntriesOf(await call.deps.viewProjects.list())) {
      final texts = await projectTexts(call.state, call.deps, p.id);
      final manifest = texts == null ? null : manifestOf(texts);
      out.add({
        'id': p.id,
        'title': p.title,
        if (p.description.isNotEmpty) 'description': p.description,
        'tags': p.tags.unlock,
        'home': ?manifest?.home,
        'pages': [
          for (final page in manifest?.pages ?? const <ViewPageDef>[])
            {
              'id': page.id,
              'title': page.title,
              'file': ?page.artifact?.file,
              'bytes': utf8.encode(texts?.docs[page.doc] ?? '').length,
            },
        ],
        'files': [
          for (final MapEntry(:key, :value)
              in texts?.docs.entries ?? const <MapEntry<String, String>>[])
            if (isArtifactFile(key))
              {'file': key, 'bytes': utf8.encode(value).length},
        ],
        // the manifest does not read: only its text can be read
        if (manifest == null) 'unreadable': true,
        'published': ?p.published?.number,
        'draft_changed': p.draftChanged,
        'in_builder': call.viewEditor.project == p.id,
      });
    }
    return ToolJson({'projects': out});
  }
}
