import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/draft_labels.dart';

import '../../../wyrm/drafts/apply_draft.dart';
import '../../../wyrm/drafts/draft_base.dart';
import '../../app_state.dart';
import '../../common/action.dart';
import '../models/view_editor_state.dart';
import 'save_view_draft_action.dart';

/// Undo, or with [redo] redo, of the builder's last edit: the draft as it
/// was, saved again. A step over an accepted draft of the inbox takes the
/// project's name and labels with it. Nothing happens when there is none.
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
    final labels = _labels(e, from.last);
    dispatchSync(_Restored(redo: redo));
    await dispatchAndWait(SaveViewDraftAction(labels: labels), notify: false);
    return null;
  }

  DraftLabels? _labels(ViewEditorState e, IMap<String, String> to) {
    final entry = viewEditor.entry;
    return entry == null
        ? null
        : labelsAcross(
            [
              for (final d in drafts.inbox)
                if (d.applied case final a? when a.project == e.project) a,
            ],
            labelsOf(entry),
            e.docs,
            to,
          );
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
