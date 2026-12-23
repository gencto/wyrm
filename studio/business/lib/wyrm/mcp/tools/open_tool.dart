import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/workspace.dart';

import '../../../redux/app_state.dart';
import '../../decode/mcp_args.dart';
import '../own_drafts.dart';
import '../project_texts.dart';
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
    final place = _place(call.args);
    switch (place) {
      case WorkspacePlace(:final workspace):
        _reach(call, workspace);
      case NodePlace(:final key):
        _reach(call, .explorer);
        final root = call.site.root;
        if (root == null || (key != root && !key.startsWith('$root/'))) {
          throw const ToolRefused(
            McpRefusal.notAllowed,
            'The node is of another site than the one on screen. The person '
            'picks the site.',
          );
        }
        if (!call.site.mayRead(key)) {
          throw const ToolRefused(
            McpRefusal.notAllowed,
            'The person has no right to read it.',
          );
        }
      case ProjectPlace(:final project, :final page):
        _reach(call, .views);
        final texts = await projectTexts(call.state, call.deps, project);
        final manifest = texts == null ? null : manifestOf(texts);
        if (manifest == null || (page != null && manifest.page(page) == null)) {
          throw const ToolRefused(
            McpRefusal.notFound,
            'There is no such project or page.',
          );
        }
      case FlowPlace():
        _reach(call, .flows);
      case InboxPlace(:final id):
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
    await call.host.open(place);
    return const ToolJson({'ok': true});
  }

  static StudioPlace _place(McpArgs args) {
    final page = args.textOr('page', like: idPattern);
    final places = <StudioPlace>[
      if (args.choice('workspace', Workspace.values, (w) => w.name)
          case final w?)
        WorkspacePlace(w),
      if (args.textOr('node') case final key?) NodePlace(key),
      if (args.textOr('project', like: idPattern) case final id?)
        ProjectPlace(id, page: page),
      if (args.textOr('flow', like: idPattern) case final id?) FlowPlace(id),
      if (args.textOr('draft', like: draftIdPattern) case final id?)
        InboxPlace(id),
    ];
    if (places.length != 1 ||
        (page != null && places.single is! ProjectPlace)) {
      throw const ToolRefused(
        McpRefusal.invalid,
        'Give one of `workspace`, `node`, `project` (with or without `page`), '
        '`flow` and `draft`.',
      );
    }
    return places.single;
  }

  static void _reach(ToolCall call, Workspace w) {
    if (!call.site.showsWorkspace(w)) {
      throw const ToolRefused(
        McpRefusal.notAllowed,
        "The person's rights do not reach that workspace.",
      );
    }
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
