import 'package:models/field_id.dart';
import 'package:models/flow_edge.dart';

import '../../../wyrm/decode/live_values.dart';
import '../../../wyrm/flow_each.dart';
import '../../../wyrm/flow_view/flow_view.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'disconnect_edge_action.dart';

/// `Unbind` of the field [row] of block [block]: its wire goes; a typed
/// parameter keeps the last value it showed. Of several wires into it, the
/// one picked ([wire]) goes, or the one the field shows ([wireInto]).
class UnbindFieldAction extends Action {
  UnbindFieldAction(this.block, this.row, {this.wire});

  final String block;
  final RowId row;
  final FlowEdge? wire;

  @override
  AppState? reduce() {
    final row = this.row;
    if (row is! FieldId) {
      return null;
    }
    final ed = flowEditor;
    final f = ed.base.fields[block]?.where((x) => x.id == row).firstOrNull;
    final port = f?.inPort;
    final wire = this.wire ?? wireInto(ed.draft, block, port, ed.shownCopies);
    if (f == null || port == null || wire == null) {
      return null;
    }
    final last = shownValueAt(state, ed.route ?? newFlowId, block, row);
    dispatchSync(
      DisconnectEdgeAction(
        block,
        port,
        wire: wire,
        param: f.spec?.name,
        keep: f.typed && last != null ? liveJsonOf(last) : null,
      ),
    );
    return null;
  }
}
