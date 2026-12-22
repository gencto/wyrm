import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/flow_edge.dart';
import 'package:models/json_value.dart';

import '../../../wyrm/mappers/flow_canvas.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Removes the wires into `<to>.<toPort>`, or [wire] alone of several.
/// Unbinding a parameter keeps the last value it had as its typed value:
/// [keep] into `cfg.<param>`, when it is JSON within [JsonValue.maxDepth]
/// and no other wire feeds the input still.
class DisconnectEdgeAction extends Action {
  DisconnectEdgeAction(
    this.to,
    this.toPort, {
    this.wire,
    this.param,
    this.keep,
  });

  final String to;
  final String toPort;

  /// The one wire to remove (an input may have one of each copy of an
  /// instance, flow-editor.md §31); null: every wire into the input.
  final FlowEdge? wire;
  final String? param;

  /// The value kept, as JSON; null when there is none or it is no JSON
  /// within the bound (`liveJsonOf`).
  final JsonValue? keep;

  @override
  AppState? reduce() {
    final d = flowEditor.draft;
    if (d == null) {
      return null;
    }
    final wire = this.wire;
    bool into(FlowEdge e) => e.to == to && e.toPort == toPort;
    final edges = d.edges.removeWhere(
      (e) => into(e) && (wire == null || e == wire),
    );
    if (wire != null && edges.length == d.edges.length) {
      return null;
    }
    final b = d.blocks[to];
    final param = this.param;
    // A live value comes from the wire: it is kept only when it is JSON
    // within the bound, since the inspector reads the config as JSON while
    // it builds. One that is not (bytes, nested past the bound) is not
    // kept: the parameter shows its default again.
    final keep = this.keep;
    final blocks =
        b != null &&
            param != null &&
            keep != null &&
            keep is! JsonNull &&
            !edges.any(into)
        ? d.blocks.add(to, b.copyWith(cfg: b.cfg.add(param, keep.raw)))
        : d.blocks;
    return state.copyWith.flowEditor(
      draft: d.copyWith(
        blocks: blocks,
        edges: edges,
      ),
      dirty: true,
      undo: undoPush(flowEditor.undo, d),
      redo: const IListConst([]),
      undoTag: null,
    );
  }
}
