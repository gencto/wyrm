import '../../app_state.dart';
import '../../common/action.dart';
import 'save_view_draft_action.dart';

/// Undo, or with [redo] redo, of the builder's last edit: the draft as it
/// was, saved again. Nothing happens when there is none.
class UndoViewEditAction extends Action {
  UndoViewEditAction({this.redo = false});

  final bool redo;

  @override
  Future<AppState?> reduce() async {
    final e = state.viewEditor;
    final from = redo ? e.redo : e.undo;
    if (from.isEmpty) {
      return null;
    }
    // The draft is on screen at once; the save follows it.
    dispatchSync(_Restored(redo: redo));
    await dispatchAndWait(SaveViewDraftAction(), notify: false);
    return null;
  }
}

class _Restored extends Action {
  _Restored({required this.redo});

  final bool redo;

  @override
  AppState reduce() {
    final e = state.viewEditor;
    final from = redo ? e.redo : e.undo;
    return state.copyWith.viewEditor(
      docs: from.last,
      undo: redo ? e.undo.add(e.docs) : e.undo.removeLast(),
      redo: redo ? e.redo.removeLast() : e.redo.add(e.docs),
      // a part that is not in that draft is not picked
      selected: viewEditor.selectedIn(from.last),
    );
  }
}
