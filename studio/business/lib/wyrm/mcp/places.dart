import 'package:models/mcp_refusal.dart';
import 'package:models/workspace.dart';

import '../../dependencies.dart';
import '../../redux/app_state.dart';
import '../decode/mcp_args.dart';
import 'project_texts.dart';
import 'studio_host.dart';
import 'studio_tool.dart';

/// The names a call may give to say where to go.
const placeNames = ['workspace', 'node', 'project', 'page', 'flow'];

/// The one place [args] name.
StudioPlace placeOf(McpArgs args) {
  final page = args.textOr('page', like: idPattern);
  final places = <StudioPlace>[
    if (args.choice('workspace', Workspace.values, (w) => w.name) case final w?)
      WorkspacePlace(w),
    if (args.textOr('node') case final key?) NodePlace(key),
    if (args.textOr('project', like: idPattern) case final id?)
      ProjectPlace(id, page: page),
    if (args.textOr('flow', like: idPattern) case final id?) FlowPlace(id),
  ];
  if (places.length != 1 || (page != null && places.single is! ProjectPlace)) {
    throw const ToolRefused(
      McpRefusal.invalid,
      'Give one of `workspace`, `node`, `project` (with or without `page`) '
      'and `flow`.',
    );
  }
  return places.single;
}

/// Refuses a [place] that is not there or that the person of [s] has no
/// right to.
Future<void> checkPlace(
  Selectors s,
  AppDependencies deps,
  StudioPlace place,
) async {
  switch (place) {
    case WorkspacePlace(:final workspace):
      _reach(s, workspace);
    case NodePlace(:final key):
      _reach(s, .explorer);
      final root = s.site.root;
      if (root == null || (key != root && !key.startsWith('$root/'))) {
        throw const ToolRefused(
          McpRefusal.notAllowed,
          'The node is of another site than the one on screen. The person '
          'picks the site.',
        );
      }
      if (!s.site.mayRead(key)) {
        throw const ToolRefused(
          McpRefusal.notAllowed,
          'The person has no right to read it.',
        );
      }
    case ProjectPlace(:final project, :final page):
      _reach(s, .views);
      final texts = await projectTexts(s.state, deps, project);
      final manifest = texts == null ? null : manifestOf(texts);
      if (manifest == null || (page != null && manifest.page(page) == null)) {
        throw const ToolRefused(
          McpRefusal.notFound,
          'There is no such project or page.',
        );
      }
    case FlowPlace():
      _reach(s, .flows);
  }
}

void _reach(Selectors s, Workspace w) {
  if (!s.site.showsWorkspace(w)) {
    throw const ToolRefused(
      McpRefusal.notAllowed,
      "The person's rights do not reach that workspace.",
    );
  }
}
