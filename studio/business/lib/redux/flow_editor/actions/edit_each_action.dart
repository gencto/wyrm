import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/undo_kind.dart';
import 'package:models/undo_tag.dart';

import '../../../wyrm/flow_each.dart';
import '../../../wyrm/mappers/flow_canvas.dart';
import '../../app_state.dart';
import '../../common/action.dart';

/// An edit of the `each` of instance [block] in the inspector
/// (flow-editor.md §31): the list, its `input`, the switch. The wires of
/// the copies follow in the same step of the history ([eachEdited]): a
/// wire stays with its item when the list is put in another order, and
/// goes with an item taken out. Typing one item again is one step for the
/// whole typing.
class EditEachAction extends Action {
  EditEachAction(this.block, this.edit);

  final String block;
  final EachEdit edit;

  @override
  AppState? reduce() {
    final d = flowEditor.draft;
    final next = d == null ? null : eachEdited(d, block, edit);
    if (d == null || next == null) {
      return null;
    }
    final tag = switch (edit) {
      EachRetyped(:final at) => UndoTag(
        UndoKind.eachItem,
        block: block,
        name: '$at',
      ),
      _ => null,
    };
    return state.copyWith.flowEditor(
      draft: next,
      dirty: true,
      undo: undoPush(
        flowEditor.undo,
        d,
        tag: tag,
        lastTag: flowEditor.undoTag,
      ),
      redo: const IListConst([]),
      undoTag: tag,
    );
  }
}
