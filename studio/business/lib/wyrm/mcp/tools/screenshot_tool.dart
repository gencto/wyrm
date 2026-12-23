import 'dart:typed_data';

import 'package:models/draft_change.dart';
import 'package:models/draft_state.dart';
import 'package:models/inbox_draft.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/view_project_content.dart';
import 'package:models/views_density.dart';

import '../../../redux/drafts/actions/read_draft_outcome_action.dart';
import '../../decode/mcp_args.dart';
import '../../drafts/apply_draft.dart';
import '../../drafts/draft_reach.dart';
import '../../drafts/kept_reads.dart';
import '../../views/view_project.dart';
import '../own_drafts.dart';
import '../project_texts.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_screenshot`: a page as Studio draws it, on live values: one that
/// is kept, or one a draft of this client proposes. Only for a client the
/// person gave *May see pages*.
final class ScreenshotTool extends StudioTool {
  const ScreenshotTool();

  @override
  McpToolId get id => .screenshot;

  @override
  String get title => 'Studio: a picture of a page';

  @override
  String get description =>
      'A PNG of one page as Studio draws it, with the values of now, at most '
      '$maxPictureSide pixels a side: a page of a kept project (`project` '
      'and `page`), or a page as a waiting draft of this client would make it '
      '(`draft`; `page` picks another than the first one it changes). An '
      'HTML page is drawn as its name only. A draft loads no picture from '
      'an address and shows only the values the kept pages of its project '
      'read already: a part that reads another key is marked, with no '
      'value. A page with parameters is drawn without them. It needs the '
      'switch *May see pages* that the person gives this client.';

  @override
  bool get seesPages => true;

  @override
  Map<String, Object?> input(StudioContract contract) => {
    'type': 'object',
    'additionalProperties': false,
    'properties': {
      'draft': {'type': 'string', 'pattern': draftIdPattern.pattern},
      for (final name in const ['project', 'page'])
        name: {'type': 'string', 'pattern': idPattern.pattern},
      'density': {
        'type': 'string',
        'enum': [for (final d in ViewsDensity.values) d.name],
      },
    },
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final args = call.args;
    final draft = args.textOr('draft', like: draftIdPattern);
    final project = args.textOr('project', like: idPattern);
    final page = args.textOr('page', like: idPattern);
    final density =
        args.choice('density', ViewsDensity.values, (d) => d.name) ??
        ViewsDensity.desktop;
    final png = await switch ((draft, project, page)) {
      (final id?, null, _) => _proposed(call, id, page, density),
      (null, final project?, final page?) => _kept(
        call,
        project,
        page,
        density,
      ),
      _ => throw const ToolRefused(
        McpRefusal.invalid,
        'Give `project` and `page`, or `draft` with or without `page`.',
      ),
    };
    if (png == null) {
      throw const ToolRefused(
        McpRefusal.notFound,
        'There is no such project or page.',
      );
    }
    return ToolPicture(png);
  }

  static Future<Uint8List?> _kept(
    ToolCall call,
    String project,
    String page,
    ViewsDensity density,
  ) async {
    final texts = await projectTexts(call.state, call.deps, project);
    return texts == null ? null : call.host.picture(texts, page, density);
  }

  /// The page as [id] would make it of its project as that is now.
  static Future<Uint8List?> _proposed(
    ToolCall call,
    String id,
    String? page,
    ViewsDensity density,
  ) async {
    final d = call.ownDraft(id);
    if (d.draft.project == null) {
      throw const ToolRefused(
        McpRefusal.invalid,
        'The draft is of a flow: it has no page.',
      );
    }
    if (d.state != DraftState.waiting) {
      throw const ToolRefused(
        McpRefusal.notFound,
        'The draft does not wait any more. An accepted page is in its '
        'project: give `project` and `page`.',
      );
    }
    final read = ReadDraftOutcomeAction(d.draft);
    await call.dispatch(read);
    final next = switch (read.outcome) {
      DraftMade(:final next) => next,
      DraftBroken() || null => throw const ToolRefused(
        McpRefusal.stale,
        'The project changed and the draft does not fit it any more.',
      ),
    };
    final shown = page ?? _firstPage(d, next);
    return shown == null
        ? null
        : call.host.picture(
            ViewProjectContent(
              id: next.id,
              title: next.labels.title,
              manifest: next.manifest,
              docs: next.docs,
            ),
            shown,
            density,
            only: KeptReads.of(read.now),
          );
  }

  /// The first page [d] has a hand in, else the one the project opens at.
  static String? _firstPage(InboxDraft d, DraftProject next) {
    final made = viewProjectIn(next);
    for (final c in d.draft.changes) {
      switch (c) {
        case PageDraftChange(:final page):
          return page;
        case ArtifactDraftChange(:final file):
          for (final p in made?.pages ?? const <ViewPageDef>[]) {
            if (artifactsOn(next, p).values.any((a) => a.file == file)) {
              return p.id;
            }
          }
        case ProjectDraftChange() || FlowDraftChange():
      }
    }
    return made?.home;
  }
}
