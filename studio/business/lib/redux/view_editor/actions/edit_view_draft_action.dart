import '../../../wyrm/views/view_editor.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import 'save_view_draft_action.dart';

/// One edit of the builder's draft (docs/design/specs/views-builder.md,
/// phase 5): [edit] applied to the page on the stage, the draft before it
/// kept for Undo, and the new one saved. Nothing happens when the edit
/// changes nothing.
class EditViewDraftAction extends Action {
  EditViewDraftAction(this.edit);

  final ViewEdit edit;

  @override
  Future<AppState?> reduce() async {
    final e = state.viewEditor;
    final done = applyViewEdit(e, edit);
    if (done == null) {
      return null;
    }
    // The edit is on screen at once; the save follows it.
    dispatchSync(_Edited(done));
    await dispatchAndWait(SaveViewDraftAction(), notify: false);
    return null;
  }
}

class _Edited extends Action {
  _Edited(this.done);

  final ViewEdited done;

  @override
  AppState reduce() {
    final e = state.viewEditor;
    return state.copyWith.viewEditor(
      docs: done.docs,
      page: done.page ?? e.page,
      selected: done.selected,
      menuPicked: done.ofMenu ? done.menu?.text : e.menuPicked,
      undo: (e.undo.length >= maxViewUndo ? e.undo.removeAt(0) : e.undo).add(
        e.docs,
      ),
      redo: const .empty(),
    );
  }
}
