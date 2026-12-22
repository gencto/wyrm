import '../../../wyrm/flow_each.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// The copy picker of an instance made once per item (flow-editor.md §31):
/// the canvas shows copy [copy] of instance [block] — its outputs' live
/// values, and the copy a wire drawn from an output reads. Nothing of the
/// flow changes.
class ShowCopyAction extends Action {
  ShowCopyAction(this.block, this.copy);

  final String block;
  final int copy;

  @override
  AppState? reduce() {
    final n = copiesOf(flowEditor.draft?.blocks[block]);
    if (n == null ||
        copy < 0 ||
        copy >= n ||
        (flowEditor.shownCopies[block] ?? 0) == copy) {
      return null;
    }
    return state.copyWith.flowEditor(
      shownCopies: flowEditor.shownCopies.add(block, copy),
    );
  }
}
