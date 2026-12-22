import 'package:models/flow_edge.dart';
import 'package:models/port_end.dart';

import '../../../wyrm/decode/live_values.dart';
import '../../../wyrm/flow_view/flow_view.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'rebind_edge_action.dart';

/// The end of [wire] dragged from its input onto the input [to]: the wire
/// moves; a typed parameter it leaves keeps the last value it showed.
class RebindFieldAction extends Action {
  RebindFieldAction(this.wire, this.to);

  /// The wire as it was, into the input it left.
  final FlowEdge wire;

  /// The input it goes into.
  final PortEnd to;

  @override
  AppState? reduce() {
    final ed = flowEditor;
    final old = ed.base.fields[wire.to]
        ?.where((f) => f.inPort == wire.toPort)
        .firstOrNull;
    final last = old == null || !old.typed
        ? null
        : shownValueAt(state, ed.route ?? newFlowId, wire.to, old.id);
    dispatchSync(
      RebindEdgeAction(
        wire,
        to.block,
        to.port,
        param: old?.spec?.name,
        keep: last == null ? null : liveJsonOf(last),
      ),
    );
    return null;
  }
}
