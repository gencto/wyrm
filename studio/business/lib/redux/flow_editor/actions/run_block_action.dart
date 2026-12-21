import 'package:async_redux/async_redux.dart';
import 'package:models/field_id.dart';
import 'package:models/port_role.dart';

import '../../../wyrm/mappers/flow_blocks.dart';
import '../../../wyrm/mappers/flow_fields.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'trigger_block_action.dart';

/// `Run` of the row [row] of the selected block (spec §19, §27): an
/// unbound trigger port fires once in the deployed flow, by the id the
/// engine knows the block by (`<instance>/<inner>` inside a custom block). A
/// block opened from the palette runs nowhere.
///
/// The `trigger` of a block the engine runs by hand (catalog `trigger:
/// true`) is one run of it (`trigger {node}`, as before 0.2.46); any other
/// trigger port takes an event (`trigger {node, port}`).
class RunBlockAction extends Action {
  RunBlockAction(this.row);

  final RowId row;

  @override
  AppState? reduce() {
    final base = flowEditor.base;
    final sel = flowEditor.selectedBlock;
    final node = sel == null ? null : engineIdOf(flowEditor.frames, sel);
    final b = sel == null ? null : base.draft?.blocks[sel];
    final f = base.fields[sel]?.where((f) => f.id == row).firstOrNull;
    final port = f?.inPort;
    if (node == null || b == null || f == null || port == null) {
      return null;
    }
    if (f.role != PortRole.trigger) {
      return null;
    }
    final whole =
        f.port == EnginePort.trigger && (base.types[b.type]?.trigger ?? false);
    // The broker's own call; a refusal comes as an error.
    _start(TriggerBlockAction(node, port: whole ? null : port));
    return null;
  }

  /// Starts [action] and does not wait for it: it brings its own state
  /// (and its own waiting state, where it has one).
  void _start(ReduxAction<AppState> action) => dispatch(action);
}
