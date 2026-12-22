import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/flow_draft.dart';

import '../../../wyrm/flow_each.dart';
import '../../../wyrm/flow_view/flow_view.dart';
import '../../../wyrm/mappers/block_cfg.dart';
import '../../../wyrm/mappers/flow_blocks.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'enter_block_action.dart';
import 'leave_block_action.dart';

/// A row of a repeated step picked in the pipeline popup (flow-progress.md
/// §3): the block the `repeat` at [path] runs (node by node from the
/// flow's own level, `FlowStep.repeat`), as its row [row] runs it (spec
/// 06 0.2.44); or a copy of a step of an instance made once per item
/// (`each`, spec 06 0.2.47): its block as that copy runs it. Back on the
/// flow's level first, through the instances on
/// the path, then into the row; the popup closes. One state for all of
/// it; nothing when the path no longer names a repeat of the draft.
class OpenRepeatRowAction extends Action {
  OpenRepeatRowAction(this.path, this.row) : step = null;

  /// The row [row] of the repeat that runs the repeated step [step] (its
  /// name, as the pipeline keys it).
  OpenRepeatRowAction.ofStep(String this.step, this.row)
    : path = const IListConst([]);

  final IList<String> path;
  final String? step;
  final int row;

  @override
  AppState? reduce() {
    final path = switch (step) {
      final name? => switch (editorStepsOf(
        state,
      ).steps.where((s) => s.name == name).firstOrNull) {
        // A step of copies opens its instance with `each` at that copy.
        final s? when s.each.isNotEmpty => s.each,
        final s? => s.repeat,
        null => const IListConst<String>([]),
      },
      null => this.path,
    };
    final levels = flowEditor.frames.length;
    final flow = rootDraft(flowEditor.frames, flowEditor.draft);
    if (path.isEmpty || row < 0 || !_reaches(flow, path)) {
      return null;
    }
    if (levels > 0) {
      dispatchSync(LeaveBlockAction(levels: levels), notify: false);
    }
    // The path was checked on the flow: each step is there.
    for (final id in path.take(path.length - 1)) {
      if (blockNameOf(flowEditor.draft?.blocks[id]?.type) case final name?) {
        dispatchSync(EnterBlockAction(name, instance: id), notify: false);
      }
    }
    final r = flowEditor.draft?.blocks[path.last];
    if (blockNameOf(r?.type) case final name? when eachOf(r) != null) {
      dispatchSync(
        EnterBlockAction(name, instance: path.last, row: row),
        notify: false,
      );
    } else if (r?.cfgText(BlockCfgKey.block) case final symbol?) {
      dispatchSync(
        EnterBlockAction(symbol, instance: path.last, row: row),
        notify: false,
      );
    }
    return state.copyWith.flowEditor(pipelineOpen: false, pipelineRow: null);
  }

  /// Whether [flow] holds the instances of [path] and the repeat at its
  /// end.
  bool _reaches(FlowDraft? flow, IList<String> path) {
    var d = flow;
    for (final id in path.take(path.length - 1)) {
      final name = blockNameOf(d?.blocks[id]?.type);
      d = d == null || name == null ? null : insideDraftOf(d, name);
    }
    final r = d?.blocks[path.last];
    return d != null &&
        r != null &&
        (opensRow(d, r) || row < (copiesOf(r) ?? 0));
  }
}
