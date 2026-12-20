import '../../../wyrm/mappers/flow_blocks.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// The row bar's picker (flow-editor.md §20): the block a `repeat` runs,
/// opened at a row, now as row [row] runs it. The frames inside it stay;
/// the values of the row before go (the watch follows the new row, its
/// snapshot fills them).
class ShowRepeatRowAction extends Action {
  ShowRepeatRowAction(this.row);

  final int row;

  @override
  AppState? reduce() {
    final open = rowFrameOf(flowEditor.frames);
    if (open == null || row < 0 || row == open.frame.row) {
      return null;
    }
    return state.copyWith.flowEditor(
      frames: flowEditor.frames.replace(open.at, open.frame.copyWith(row: row)),
      ports: flowEditor.ports.clear(),
    );
  }
}
