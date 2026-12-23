import 'package:models/draft_fault.dart';
import 'package:models/mcp_refusal.dart';
import 'package:models/mcp_tool_id.dart';
import 'package:models/view_check_level.dart';

import '../../decode/draft.dart';
import '../../decode/mcp_args.dart';
import '../draft_check.dart';
import '../project_texts.dart';
import '../studio_host.dart';
import '../studio_tool.dart';

/// `studio_draft_check`: the faults of a draft and what it would change;
/// nothing is kept, the person is not asked.
final class DraftCheckTool extends StudioTool {
  const DraftCheckTool();

  @override
  McpToolId get id => .draftCheck;

  @override
  String get title => 'Studio: check a draft';

  @override
  String get description =>
      'Checks a draft of a change of the screens or of one dataflow, and '
      'keeps nothing. The answer has `ok`, the `faults` (with the level '
      '`bad` it cannot be accepted) and, for each change, what it would '
      'add and remove. A page, an artifact and a flow are given whole. '
      '`base` is the hash studio_project_read gave with the last part, or a '
      "flow's version; null for something new. Whether the keys exist is "
      'not checked here.';

  @override
  Map<String, Object?> input(StudioContract contract) => {
    for (final MapEntry(:key, :value) in contract.draftSchema.entries.entries)
      key: value,
  };

  @override
  Future<ToolAnswer> run(ToolCall call) async {
    if (draftBytes(call.args.json) > maxDraftBytes) {
      throw const ToolRefused(McpRefusal.tooBig, 'A draft is at most 2 MiB.');
    }
    switch (draftOfJson(call.args.json)) {
      case DraftUnreadable(:final faults):
        return ToolJson({'ok': false, 'faults': _said(faults)});
      case DraftReadable(:final draft):
        final now = switch (draft.project) {
          final id? => await projectTexts(call.state, call.deps, id),
          null => null,
        };
        final faults = checkDraft(
          draft,
          site: call.site,
          flows: call.flows,
          parts: call.contract.parts,
          now: now,
        );
        return ToolJson({
          'ok': !faults.any((f) => f.level == ViewCheckLevel.bad),
          'faults': _said(faults),
          'changes': [for (final c in draft.changes) draftDifference(c, now)],
        });
    }
  }

  /// The first [maxFaults], those that refuse the draft before the rest.
  static List<Map<String, Object?>> _said(Iterable<DraftFault> faults) => [
    for (final f in [
      ...faults.where((f) => f.level == ViewCheckLevel.bad),
      ...faults.where((f) => f.level != ViewCheckLevel.bad),
    ].take(maxFaults))
      {
        'level': f.level.name,
        'text': f.text,
        'change': ?f.change,
        'at': ?f.at,
        'part': ?f.part,
        'key': ?f.key,
      },
  ];
}
