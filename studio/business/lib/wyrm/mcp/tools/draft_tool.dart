import 'dart:convert';

import 'package:models/mcp_tool_id.dart';

import '../../../redux/drafts/actions/take_draft_action.dart';
import '../../drafts/draft_answer.dart';
import '../draft_answers.dart';
import '../own_drafts.dart';
import '../studio_host.dart';
import '../studio_tool.dart';
import 'draft_check_tool.dart';

/// `studio_draft`: puts a draft into the person's inbox (ADR 0058, amendment
/// 2). Nothing else changes: the person accepts it in Studio, or does not.
final class DraftTool extends StudioTool {
  const DraftTool();

  @override
  McpToolId get id => .draft;

  @override
  String get title => 'Studio: propose a change';

  @override
  String get description =>
      "Proposes a change of the person's screens or of one dataflow: it "
      'waits in the inbox of Studio, and nothing else changes. The person '
      'accepts or declines it there; studio_draft_status says which. It is '
      'about one project (`project` with changes of the kinds project, page, '
      'artifact) or one flow (a single change of the kind flow, no '
      '`project`). A page, an HTML page and a flow are given whole. `base` is '
      'as in studio_draft_check. The answer has `ok`, the `id` of the draft '
      'and its `faults`; with one of the level `bad` nothing was proposed: '
      'correct it and send the whole draft again. Each call that is taken is '
      'one more draft. Publishing, who may open a project, the right to set '
      "values and removing anything are the person's own: a draft cannot ask "
      'for them.';

  @override
  bool get readOnly => false;

  @override
  bool get idempotent => false;

  @override
  Map<String, Object?> input(StudioContract contract) => draftInput(contract);

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final take = TakeDraftAction(
      jsonEncode(call.args.json.raw),
      source: call.asSource,
      // the check takes seconds: a client that hears `locked`, or is gone,
      // must have left no draft behind
      still: () =>
          call.session.isAvailable &&
          !call.device.locked &&
          call.studioMcp.clients.any((c) => c.id == call.client.id),
    );
    await call.dispatch(take);
    final answer = take.answer;
    return ToolJson({
      ...switch (answer) {
        DraftTaken(:final id) => {'ok': true, 'id': id},
        DraftRefused() => const {'ok': false},
      },
      ...faultsSaid(answer.faults),
    });
  }
}
