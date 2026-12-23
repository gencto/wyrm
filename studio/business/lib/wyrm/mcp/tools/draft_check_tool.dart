import 'dart:convert';

import 'package:models/mcp_tool_id.dart';

import '../../../redux/drafts/actions/check_draft_action.dart';
import '../draft_answers.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_draft_check`: the faults of a draft and what it would change, by
/// the inbox's own check; nothing is kept, the person is not asked.
final class DraftCheckTool extends StudioTool {
  const DraftCheckTool();

  @override
  McpToolId get id => .draftCheck;

  @override
  String get title => 'Studio: check a draft';

  @override
  String get description =>
      'Checks a draft of a change of the screens or of one dataflow as '
      'studio_draft does, and keeps nothing. The answer has `ok` (it would be '
      'taken), the `faults` (one of the level `bad` refuses the draft; '
      '`more_faults` counts those left out) and, for each change, what it '
      'would add and remove. A page, an HTML page and a flow are given whole. '
      '`base` is the hash studio_project_read gave with the last part, or '
      "the version in the flow's definition; null for something new. "
      'The keys are looked up in the live tree, and a flow is checked by the '
      'engine of the site on screen.';

  @override
  Map<String, Object?> input(StudioContract contract) => draftInput(contract);

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    final check = CheckDraftAction(jsonEncode(call.args.json.raw));
    await call.dispatch(check);
    final checked = check.checked;
    return ToolJson({
      'ok': checked.good != null,
      ...faultsSaid(checked.faults),
      'changes': differencesSaid(checked),
    });
  }
}

/// The schema of a draft as the arguments of a tool.
Map<String, Object?> draftInput(StudioContract contract) => {
  for (final MapEntry(:key, :value) in contract.draftSchema.entries.entries)
    key: value,
};
