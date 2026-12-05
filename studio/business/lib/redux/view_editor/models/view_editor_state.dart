import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

import '../../../wyrm/decode/view_draft.dart';

part 'view_editor_state.freezed.dart';

/// The views builder (docs/design/specs/views-builder.md, phase 5): the
/// draft of one kept project as it is edited.
@freezed
abstract class ViewEditorState with _$ViewEditorState {
  const factory ViewEditorState({
    /// The id of the project being edited; null: the editor is closed.
    String? project,

    /// The file of its manifest among [docs].
    String? manifest,

    /// The draft: file name → text (the manifest and every page).
    @Default(IMapConst({})) IMap<String, String> docs,

    /// The id of the page on the stage.
    String? page,

    /// The id of the part picked on the stage.
    String? selected,

    /// The entry picked in *Menu*: `2` or `2/0` (`MenuPath`).
    String? menuPicked,

    /// The drafts before each edit, the last one last; and those undone.
    @Default(IListConst([])) IList<IMap<String, String>> undo,
    @Default(IListConst([])) IList<IMap<String, String>> redo,

    /// The width the stage shows and a cell's width is set at.
    @Default(ViewCellWidth.desktop) ViewCellWidth width,
  }) = _ViewEditorState;
}
