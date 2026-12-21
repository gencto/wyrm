import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/flow_edge.dart';
import 'package:models/json_value.dart';

import '../../../wyrm/mappers/flow_blocks.dart';
import '../../../wyrm/mappers/flow_canvas.dart';

import '../../app_state.dart';
import '../../common/action.dart';

/// Moves the wire into `<oldTo>.<oldToPort>` so that it feeds
/// `<to>.<toPort>` instead (a wire picked up from its input and dropped on
/// another, spec §4). Its source stays; a wire already into the new input
/// is replaced, as by `ConnectPortsAction`. The input it leaves keeps the
/// last value it had when it is a parameter: [keep] into `cfg.<param>`, as
/// `DisconnectEdgeAction` does.
class RebindEdgeAction extends Action {
  RebindEdgeAction(
    this.oldTo,
    this.oldToPort,
    this.to,
    this.toPort, {
    this.param,
    this.keep,
  });

  final String oldTo;
  final String oldToPort;
  final String to;
  final String toPort;
  final String? param;

  /// The value kept, as JSON; null when there is none or it is no JSON
  /// within the bound (`liveJsonOf`).
  final JsonValue? keep;

  @override
  AppState? reduce() {
    final d = flowEditor.draft;
    if (d == null || (oldTo == to && oldToPort == toPort)) {
      return null;
    }
    final wire = d.edges
        .where((e) => e.to == oldTo && e.toPort == oldToPort)
        .firstOrNull;
    if (wire == null || wire.from == to) {
      return null;
    }
    final b = d.blocks[oldTo];
    final param = this.param;
    // A live value comes from the wire: it is kept only when it is JSON
    // within the bound, since the inspector reads the config as JSON while
    // it builds. One that is not (bytes, nested past the bound) is not
    // kept: the parameter shows its default again.
    final keep = this.keep;
    final blocks =
        b != null && param != null && keep != null && keep is! JsonNull
        ? d.blocks.add(oldTo, b.copyWith(cfg: b.cfg.add(param, keep.raw)))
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
              .removeWhere(
                (e) =>
                    (e.to == oldTo && e.toPort == oldToPort) ||
                    (e.to == to && e.toPort == toPort),
              )
              .add(
                FlowEdge(
                  from: wire.from,
                  fromPort: wire.fromPort,
                  fromCopy: wire.fromCopy,
                  to: to,
                  toPort: toPort,
                ),
              ),
        ),
      ),
      dirty: true,
      undo: undoPush(flowEditor.undo, d),
      redo: const IListConst([]),
      undoTag: null,
    );
  }
}
