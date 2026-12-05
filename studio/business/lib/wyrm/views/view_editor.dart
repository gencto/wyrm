import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/json_value.dart';

import '../../common/memo.dart';
import '../../redux/view_editor/models/view_editor_state.dart';
import '../decode/view_doc.dart';
import '../decode/view_draft.dart';
import '../decode/view_project.dart';
import 'view_project.dart';

/// How many edits Undo goes back.
const maxViewUndo = 100;

/// One edit of the builder (docs/design/specs/views-builder.md, phase 5),
/// on the page on the stage and the part picked there.
sealed class ViewEdit {
  const ViewEdit();
}

/// A part of [type] from the palette, added to the picked container.
final class ViewEditAdd extends ViewEdit {
  const ViewEditAdd(this.type);

  final String type;
}

/// The picked part is removed with what it holds.
final class ViewEditRemove extends ViewEdit {
  const ViewEditRemove();
}

/// The picked part moves [by] places among its container's children.
final class ViewEditMove extends ViewEdit {
  const ViewEditMove(this.by);

  final int by;
}

/// The picked part's cell: [columns] at the stage's width, or [rows]
/// (0: as high as its content).
final class ViewEditCell extends ViewEdit {
  const ViewEditCell({this.columns, this.rows});

  final int? columns;
  final int? rows;
}

/// The picked part's property [name] is [value]; null takes it away.
final class ViewEditProp extends ViewEdit {
  const ViewEditProp(this.name, this.value);

  final String name;
  final JsonValue? value;
}

/// A new dashboard page titled [title], shown on the stage.
final class ViewEditAddPage extends ViewEdit {
  const ViewEditAddPage(this.title);

  final String title;
}

/// The draft after an edit: the texts, the part picked, and the page shown
/// when the edit changed it.
final class ViewEdited {
  const ViewEdited(this.docs, {this.selected, this.page});

  final IMap<String, String> docs;
  final String? selected;
  final String? page;
}

/// The pages of the draft [docs] by its manifest; none when it does not
/// read.
List<ViewPageDef> editorPagesOf(IMap<String, String> docs, String? manifest) {
  try {
    return viewProjectOf(docs[manifest ?? ''] ?? '').pages;
  } on FormatException {
    return const [];
  }
}

final _draft = Memo<ViewPageDraft?>();

/// The draft of the page on the stage of [e]; null when there is none or
/// its document does not read. Kept while the document is the same text.
ViewPageDraft? stageDraftOf(ViewEditorState e) {
  final doc = editorPagesOf(
    e.docs,
    e.manifest,
  ).where((p) => p.id == e.page).firstOrNull?.doc;
  final text = e.docs[doc ?? ''];
  return _draft.of([text], () => text == null ? null : pageDraftOf(text));
}

/// [edit] applied to [e]; null when it changes nothing.
ViewEdited? applyViewEdit(ViewEditorState e, ViewEdit edit) {
  if (edit case ViewEditAddPage(:final title)) {
    return _addPage(e, title);
  }
  final pageDef = editorPagesOf(
    e.docs,
    e.manifest,
  ).where((p) => p.id == e.page).firstOrNull;
  final was = stageDraftOf(e);
  if (pageDef == null || was == null) {
    return null;
  }
  final picked = e.selected;
  var selected = picked;
  final ViewPageDraft now;
  switch (edit) {
    case ViewEditAdd(:final type):
      final added = addPart(was, type, into: containerFor(was, picked));
      if (added == null) {
        return null;
      }
      now = added.draft;
      selected = added.id;
    case ViewEditRemove():
      if (picked == null) {
        return null;
      }
      now = removePart(was, picked);
      selected = null;
    case ViewEditMove(:final by):
      final holder = picked == null ? null : parentOf(was, picked);
      final holding = holder == null ? null : was.parts[holder];
      if (picked == null || holding == null) {
        return null;
      }
      final at = childIdsOfPart(holding).indexOf(picked);
      now = movePart(was, picked, to: at + by);
    case ViewEditCell(:final columns, :final rows):
      if (picked == null) {
        return null;
      }
      now = setCell(was, picked, at: e.width, columns: columns, rows: rows);
    case ViewEditProp(:final name, :final value):
      if (picked == null) {
        return null;
      }
      now = setProp(was, picked, name, value);
    case ViewEditAddPage():
      return null;
  }
  if (now == was) {
    return null;
  }
  return ViewEdited(
    e.docs.add(pageDef.doc, pageDraftText(now)),
    selected: selected,
  );
}

ViewEdited? _addPage(ViewEditorState e, String title) {
  final manifest = e.manifest;
  final text = e.docs[manifest ?? ''];
  final name = title.trim();
  if (manifest == null || text == null || name.isEmpty) {
    return null;
  }
  final taken = {for (final p in editorPagesOf(e.docs, manifest)) p.id};
  final words = RegExp('[a-z0-9]+')
      .allMatches(name.toLowerCase())
      .map((m) => m.group(0)!)
      .join('-');
  final base = words.isEmpty ? 'page' : words;
  var id = base;
  for (var n = 2; taken.contains(id); n++) {
    id = '$base-$n';
  }
  final doc = '$id.a2ui.jsonl';
  final next = manifestWithPage(text, id: id, title: name, doc: doc);
  if (next == null || e.docs.containsKey(doc)) {
    return null;
  }
  return ViewEdited(
    e.docs
        .add(manifest, next)
        .add(doc, pageDraftText(emptyGridPage('${e.project}-$id'))),
    page: id,
  );
}

final _lines = Memo<List<String>>();

/// The page on the stage of [e] as the surface takes it; none when its
/// document does not read. Kept while the draft is the same.
List<String> stageLinesOf(ViewEditorState e) {
  final draft = stageDraftOf(e);
  return _lines.of([
    draft,
  ], () => draft == null ? const [] : parseViewDoc(pageDraftText(draft)).lines);
}

/// Where the picked part sits on its grid, at one width of the stage.
final class ViewCellPlace {
  const ViewCellPlace({required this.columns, required this.rows});

  final int columns;

  /// 0: as high as its content.
  final int rows;
}

/// The cell of the part [id] of [d] at the width [at]: a panel takes
/// `tablet` (the desktop's width without it), a phone `phone` (the whole
/// row without it). Null when the part is not on a grid.
ViewCellPlace? cellPlaceOf(ViewPageDraft d, String id, ViewCellWidth at) {
  final cell = cellOf(d, id);
  if (cell == null) {
    return null;
  }
  int? n(String name) => switch (cell.fields[name]) {
    JsonNumber(:final value) => value.round(),
    _ => null,
  };
  final w = n('w') ?? 12;
  return ViewCellPlace(
    columns: switch (at) {
      .desktop => w,
      .tablet => n('tablet') ?? w,
      .phone => n('phone') ?? 12,
    },
    rows: n('h') ?? 0,
  );
}
