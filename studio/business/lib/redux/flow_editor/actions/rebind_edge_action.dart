import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/flow_edge.dart';
import 'package:models/json_value.dart';
import 'package:models/port_end.dart';

import '../../../wyrm/mappers/flow_blocks.dart';
import '../../../wyrm/mappers/flow_canvas.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Moves [wire] so that it feeds `<to>.<toPort>` instead (a wire picked up
/// from its input and dropped on another, spec §4). Its source stays, and
/// the other wires into the input it leaves. A wire already into the new
/// input is replaced, as by `ConnectPortsAction`. The input it leaves keeps
/// the last value it had when it is a parameter: [keep] into `cfg.<param>`,
/// as `DisconnectEdgeAction` does.
///
/// A wire into one copy of an instance stays that copy's on another input
/// of the instance; it replaces what fed that copy there, not the wires of
/// the other copies.
class RebindEdgeAction extends Action {
  RebindEdgeAction(this.wire, this.to, this.toPort, {this.param, this.keep});

  final FlowEdge wire;
  final String to;
  final String toPort;
  final String? param;

  /// The value kept, as JSON; null when there is none or it is no JSON
  /// within the bound (`liveJsonOf`).
  final JsonValue? keep;

  @override
  AppState? reduce() {
    final d = flowEditor.draft;
    if (d == null ||
        wire.target == PortEnd(to, toPort) ||
        wire.from == to ||
        !d.edges.contains(wire)) {
      return null;
    }
    final copy = wire.to == to ? wire.toCopy : null;
    bool replaced(FlowEdge e) =>
        e.target == PortEnd(to, toPort) &&
        (copy == null || e.toCopy == null || e.toCopy == copy);
    final b = d.blocks[wire.to];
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
            !d.edges.any((e) => e != wire && e.target == wire.target)
        ? d.blocks.add(wire.to, b.copyWith(cfg: b.cfg.add(param, keep.raw)))
        : d.blocks;
    return state.copyWith.flowEditor(
      scopePrompt: scopeAsked(flowEditor.allTypes, d, to, toPort)
          ? to
          : flowEditor.scopePrompt,
      draft: pinBound(
        flowEditor.allTypes,
        d.copyWith(
          blocks: blocks,
          edges: d.edges
              .removeWhere((e) => e == wire || replaced(e))
              .add(wire.copyWith(to: to, toPort: toPort, toCopy: copy)),
        ),
      ),
      dirty: true,
      undo: undoPush(flowEditor.undo, d),
      redo: const IListConst([]),
      undoTag: null,
    );
  }
}
