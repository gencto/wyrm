import 'package:fast_immutable_collections/fast_immutable_collections.dart';

import '../../../wyrm/views/view_editor.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/view_editor_state.dart';

/// The builder's draft becomes [docs], whole, as one edit: its Undo gives
/// back what was there (an accepted draft of the inbox, or its Undo). The
/// save is the caller's next step.
class PutViewTextsAction extends Action {
  PutViewTextsAction(this.docs);

  final IMap<String, String> docs;

  @override
  AppState? reduce() {
    final e = state.viewEditor;
    if (e.project == null) {
      return null;
    }
    final pages = editorPagesOf(docs, e.manifest);
    final kept = pages.any((p) => p.id == e.page);
    return state.copyWith(
      viewEditor: e.copyWith(
        docs: docs,
        page: kept ? e.page : pages.firstOrNull?.id,
        selected: kept ? viewEditor.selectedIn(docs) : null,
        menuPicked: null,
        undo: undoWith(e),
        redo: const .empty(),
      ),
    );
  }
}

/// The steps of Undo of [e] with what it holds now as the last one.
IList<IMap<String, String>> undoWith(ViewEditorState e) =>
    (e.undo.length >= maxViewUndo ? e.undo.removeAt(0) : e.undo).add(e.docs);
