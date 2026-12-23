import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/json_value.dart';
import 'package:models/view_action_kind.dart';
import 'package:models/view_artifact.dart';
import 'package:models/view_compare.dart';
import 'package:models/view_part_state.dart';

import '../../common/memo.dart';
import '../../redux/view_editor/models/view_editor_state.dart';
import '../artifacts/artifact_import.dart';
import '../artifacts/artifact_page.dart';
import '../decode/artifact_decl.dart';
import '../decode/view_action_form.dart';

import '../decode/view_doc.dart';
import '../decode/view_draft.dart';
import '../decode/view_project.dart';
import '../decode/view_props.dart';
import '../decode/view_rules_form.dart';
import 'view_menu.dart';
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

/// The picked part's box on its canvas or in its stack: each side that is
/// given, in the holder's units. With [of] the box is of that part, and
/// the part is picked (a drag on the stage moves the holder's child, while
/// the press picked the deepest part under the pointer).
final class ViewEditBox extends ViewEdit {
  const ViewEditBox({this.of, this.x, this.y, this.w, this.h});

  final String? of;

  final int? x;
  final int? y;
  final int? w;
  final int? h;
}

/// The picked part's property [name] is [value]; null takes it away.
final class ViewEditProp extends ViewEdit {
  const ViewEditProp(this.name, this.value);

  /// The property [name] as [text] typed into its field writes it.
  ViewEditProp.typed(String name, String text)
    : this(name, propValueOf(name, text));

  final String name;
  final JsonValue? value;
}

/// What the picked part does when pressed: [kind] (null: nothing).
final class ViewEditActionKind extends ViewEdit {
  const ViewEditActionKind(this.kind);

  final ViewActionKind? kind;
}

/// A field of the picked part's *On press* form, as typed.
final class ViewEditActionField extends ViewEdit {
  const ViewEditActionField(this.field, this.text);

  final ViewActionField field;
  final String text;
}

/// An edit of the picked part's *Rules*
/// (docs/design/specs/views-builder.md, phase 8). A condition is named by
/// its rule's place; null is *Show when*.
sealed class ViewRuleEdit extends ViewEdit {
  const ViewRuleEdit();
}

/// The key a condition reads, as typed (empty: *Show when* is taken away).
final class RuleEditKey extends ViewRuleEdit {
  const RuleEditKey(this.at, this.text);

  final int? at;
  final String text;
}

/// How a condition compares.
final class RuleEditCompare extends ViewRuleEdit {
  const RuleEditCompare(this.at, this.compare);

  final int? at;
  final ViewCompare compare;
}

/// The value a condition compares with, as typed.
final class RuleEditValue extends ViewRuleEdit {
  const RuleEditValue(this.at, this.text);

  final int? at;
  final String text;
}

/// The state the rule [at] gives.
final class RuleEditState extends ViewRuleEdit {
  const RuleEditState(this.at, this.state);

  final int at;
  final ViewPartState state;
}

/// One more rule, after the others.
final class RuleEditAdd extends ViewRuleEdit {
  const RuleEditAdd();
}

/// The rule [at] is removed.
final class RuleEditRemove extends ViewRuleEdit {
  const RuleEditRemove(this.at);

  final int at;
}

/// A new page titled [title], shown on the stage: a dashboard (a grid),
/// or a mimic (a canvas) with [canvas].
final class ViewEditAddPage extends ViewEdit {
  const ViewEditAddPage(this.title, {this.canvas = false});

  final String title;
  final bool canvas;
}

/// The HTML file [html] taken into the project as a page of its own
/// (ADR 0058), shown on the stage. [name] is the name it had on disk.
final class ViewEditImportPage extends ViewEdit {
  const ViewEditImportPage({required this.name, required this.html});

  final String name;
  final String html;
}

/// *Allow setting values* of the HTML page on the stage, or of the picked
/// part that holds one.
final class ViewEditAllowWrites extends ViewEdit {
  const ViewEditAllowWrites({required this.on});

  final bool on;
}

/// An edit of the project's menu (the manifest's `nav`), on the entry
/// picked in *Menu*.
sealed class ViewMenuEdit extends ViewEdit {
  const ViewMenuEdit();
}

/// An item for the page on the stage.
final class MenuEditAddPage extends ViewMenuEdit {
  const MenuEditAddPage();
}

/// A group named [label].
final class MenuEditAddGroup extends ViewMenuEdit {
  const MenuEditAddGroup(this.label);

  final String label;
}

final class MenuEditRemove extends ViewMenuEdit {
  const MenuEditRemove();
}

final class MenuEditMove extends ViewMenuEdit {
  const MenuEditMove(this.by);

  final int by;
}

/// Into the group before it, or out of its group.
final class MenuEditNest extends ViewMenuEdit {
  const MenuEditNest();
}

/// One item per child of the node of a parameter ([on]), or back.
final class MenuEditEach extends ViewMenuEdit {
  const MenuEditEach({required this.on});

  final bool on;
}

/// The draft after an edit: the texts, the part picked, and the page shown
/// when the edit changed it.
final class ViewEdited {
  const ViewEdited(
    this.docs, {
    this.selected,
    this.page,
    this.menu,
    this.ofMenu = false,
  });

  final IMap<String, String> docs;
  final String? selected;
  final String? page;

  /// The entry picked in *Menu* after an edit of the menu.
  final MenuPath? menu;

  /// It was an edit of the menu: [menu] is the entry picked after it.
  final bool ofMenu;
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

/// *Allow setting values* of [a] as it is written down: for the bytes of
/// its file now. Null: off, or the project has no such file to allow.
String? _permission(ViewEditorState e, ViewArtifact a, {required bool on}) {
  final html = e.docs[a.file];
  return on && html != null && artifactFileFault(html) == null
      ? artifactHash(html)
      : null;
}

ViewPageDef? _stagePage(ViewEditorState e) => editorPagesOf(
  e.docs,
  e.manifest,
).where((p) => p.id == e.page).firstOrNull;

/// The HTML page the builder shows the declaration of: the page on the
/// stage, or the one in the picked part; null when it is neither.
ViewArtifact? pickedArtifactOf(ViewEditorState e) {
  if (_stagePage(e)?.artifact case final a?) {
    return a;
  }
  final part = stageDraftOf(e)?.parts[e.selected ?? ''];
  return part == null || partTypeOf(part) != artifactPart
      ? null
      : viewArtifactOf(part.entries);
}

/// The page on the stage when it is an HTML file.
ViewArtifact? stageArtifactOf(ViewEditorState e) => _stagePage(e)?.artifact;

final _draft = Memo<ViewPageDraft?>();

/// The draft of the page on the stage of [e]; null when there is none or
/// its document does not read. Kept while the document is the same text.
ViewPageDraft? stageDraftOf(ViewEditorState e) {
  final page = _stagePage(e);
  final text = page?.artifact == null ? e.docs[page?.doc ?? ''] : null;
  return _draft.of([text], () => text == null ? null : pageDraftOf(text));
}

/// [edit] applied to [e]; null when it changes nothing.
ViewEdited? applyViewEdit(ViewEditorState e, ViewEdit edit) {
  if (edit case ViewEditAddPage(:final title, :final canvas)) {
    return _addPage(e, title, canvas: canvas);
  }
  if (edit case final ViewMenuEdit menu) {
    return _editMenu(e, menu);
  }
  if (edit case ViewEditImportPage(:final name, :final html)) {
    return importedPage(e, name, html);
  }
  if ((edit, _stagePage(e)) case (
    ViewEditAllowWrites(:final on),
    ViewPageDef(:final id, :final artifact?),
  )) {
    final manifest = e.manifest ?? '';
    final given = _permission(e, artifact, on: on);
    if (on && given == null) {
      return null;
    }
    final text = manifestWithArtifact(
      e.docs[manifest] ?? '',
      id,
      artifact.copyWith(allowWrites: given),
    );
    return text == null || artifact.allowWrites == given
        ? null
        : ViewEdited(e.docs.add(manifest, text));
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
    case ViewEditBox(:final of, :final x, :final y, :final w, :final h):
      final id = of ?? picked;
      if (id == null) {
        return null;
      }
      now = setBox(was, id, x: x, y: y, w: w, h: h);
      selected = id;
    case ViewEditProp(:final name, :final value):
      if (picked == null) {
        return null;
      }
      now = claimedPart(
        e.docs,
        setProp(was, picked, name, value),
        picked,
        name,
      );
    case ViewEditAllowWrites(:final on):
      final artifact = pickedArtifactOf(e);
      final given = artifact == null ? null : _permission(e, artifact, on: on);
      if (picked == null || artifact == null || (on && given == null)) {
        return null;
      }
      now = setProp(
        was,
        picked,
        'allowWrites',
        given == null ? null : JsonText(given),
      );
    case ViewEditActionKind() || ViewEditActionField():
      final form = picked == null ? null : actionFormOf(was, picked);
      if (picked == null || form == null) {
        return null;
      }
      final next = switch (edit) {
        ViewEditActionKind(:final kind) => form.withKind(kind),
        ViewEditActionField(:final field, :final text) => form.withField(
          field,
          text,
        ),
        _ => form,
      };
      now = withActionForm(
        was,
        picked,
        next,
        params: [
          ...?editorPagesOf(
            e.docs,
            e.manifest,
          ).where((p) => p.id == next.page.trim()).firstOrNull?.params.keys,
        ],
      );
    case final ViewRuleEdit rule:
      final form = picked == null ? null : rulesFormOf(was, picked);
      final next = form == null ? null : _ruled(form, rule);
      if (picked == null || next == null) {
        return null;
      }
      now = withRulesForm(was, picked, next);
    case ViewEditAddPage() || ViewEditImportPage() || ViewMenuEdit():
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

/// [form] after [edit]; null when the edit names a rule that is not there
/// or one the part does not take.
ViewRulesForm? _ruled(ViewRulesForm form, ViewRuleEdit edit) {
  ViewRulesForm? on(int? at, ViewConditionForm Function(ViewConditionForm) f) =>
      switch (form.conditionAt(at)) {
        final c? => form.withCondition(at, f(c)),
        null => null,
      };
  return switch (edit) {
    RuleEditKey(:final at, :final text) => on(at, (c) => c.withKey(text)),
    RuleEditCompare(:final at, :final compare) => on(
      at,
      (c) => c.withCompare(compare),
    ),
    RuleEditValue(:final at, :final text) => on(at, (c) => c.withValue(text)),
    RuleEditState(:final at, :final state) =>
      at < form.rules.length ? form.withState(at, state) : null,
    RuleEditAdd() => form.states ? form.added() : null,
    RuleEditRemove(:final at) =>
      at < form.rules.length ? form.removed(at) : null,
  };
}

ViewEdited? _addPage(
  ViewEditorState e,
  String title, {
  required bool canvas,
}) {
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
        .add(
          doc,
          pageDraftText(
            canvas
                ? emptyCanvasPage('${e.project}-$id')
                : emptyGridPage('${e.project}-$id'),
          ),
        ),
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

/// Where the picked part sits on its canvas, in the sheet's units.
final class ViewBoxPlace {
  const ViewBoxPlace({
    required this.x,
    required this.y,
    required this.w,
    required this.h,
    this.percent = false,
  });

  final int x;
  final int y;
  final int w;
  final int h;

  /// In percent of a stack's area; else in the units of a canvas's sheet.
  final bool percent;
}

/// The box of the part [id] of [d]; null when the part is neither on a
/// canvas nor in a stack.
ViewBoxPlace? boxPlaceOf(ViewPageDraft d, String id) {
  final box = boxOf(d, id);
  if (box == null) {
    return null;
  }
  int n(String name) => switch (box.fields[name]) {
    JsonNumber(:final value) => value.round(),
    _ => 0,
  };
  return ViewBoxPlace(
    x: n('x'),
    y: n('y'),
    w: n('w'),
    h: n('h'),
    percent: boxInPercent(d, id),
  );
}

/// The project of the draft [e]; null when its manifest does not read.
ViewProject? editorProjectOf(ViewEditorState e) {
  try {
    return viewProjectOf(e.docs[e.manifest ?? ''] ?? '');
  } on FormatException {
    return null;
  }
}

ViewEdited? _editMenu(ViewEditorState e, ViewMenuEdit edit) {
  final manifest = e.manifest;
  final project = editorProjectOf(e);
  if (manifest == null || project == null) {
    return null;
  }
  final nav = project.nav;
  final picked = MenuPath.of(e.menuPicked);
  final stage = project.page(e.page ?? '');
  final MenuEdited? done;
  switch (edit) {
    case MenuEditAddPage():
      done = stage == null ? null : menuAddPage(nav, stage.id, picked);
    case MenuEditAddGroup(:final label):
      done = label.trim().isEmpty ? null : menuAddGroup(nav, label.trim());
    case MenuEditRemove():
      done = picked == null ? null : menuRemove(nav, picked);
    case MenuEditMove(:final by):
      done = picked == null ? null : menuMove(nav, picked, by);
    case MenuEditNest():
      done = picked == null ? null : menuNest(nav, picked);
    case MenuEditEach(:final on):
      final entry = menuEntryAt(nav, picked);
      // A page item repeats its own page; a group repeats the stage's.
      final page = entry?.label == null
          ? project.page(entry?.page ?? '')
          : stage;
      final param = page?.params.keys.firstOrNull;
      done = picked == null || (on && param == null)
          ? null
          : menuEach(
              nav,
              picked,
              page: page?.id,
              param: on ? param : null,
            );
  }
  final text = done == null
      ? null
      : manifestWithNav(e.docs[manifest] ?? '', done.nav);
  if (done == null || text == null || text == e.docs[manifest]) {
    return null;
  }
  return ViewEdited(
    e.docs.add(manifest, text),
    selected: e.selected,
    menu: done.picked,
    ofMenu: true,
  );
}

/// One page of the draft, as *Pages* shows it.
final class EditorPageInfo {
  const EditorPageInfo({
    required this.id,
    required this.title,
    required this.elements,
    required this.root,
    required this.params,
    required this.home,
    this.html = false,
  });

  final String id;
  final String title;

  /// How many parts the page has, its root not counted.
  final int elements;

  /// The root part's type (`Grid`, `Column`); empty when the document does
  /// not read.
  final String root;

  /// Parameter name → the node its value is a child of.
  final Map<String, String> params;

  /// The project opens on it.
  final bool home;

  /// It is an HTML file (ADR 0058).
  final bool html;
}

final _infos = Memo<List<EditorPageInfo>>();

/// The pages of the draft [e] with what *Pages* says of each. Kept while
/// the draft's texts are the same.
List<EditorPageInfo> pageInfosOf(ViewEditorState e) => _infos.of([e.docs], () {
  final project = editorProjectOf(e);
  if (project == null) {
    return const [];
  }
  return [
    for (final p in project.pages)
      () {
        final text = p.artifact == null ? e.docs[p.doc] : null;
        final draft = text == null ? null : pageDraftOf(text);
        final layers = draft == null ? const <ViewLayer>[] : layersOf(draft);
        return EditorPageInfo(
          id: p.id,
          title: p.title,
          elements: layers.isEmpty ? 0 : layers.length - 1,
          root: layers.firstOrNull?.type ?? '',
          html: p.artifact != null,
          params: p.params,
          home: p.id == project.home,
        );
      }(),
  ];
});

/// One row of *Menu*.
final class EditorMenuRow {
  const EditorMenuRow({
    required this.path,
    required this.text,
    required this.group,
    this.each,
    this.param,
  });

  final MenuPath path;

  /// A group's label, or a page's title.
  final String text;
  final bool group;

  /// The parameter it shows one item per child of; null: none.
  final String? each;

  /// The first parameter of its own page (a page entry).
  final String? param;
}

/// The rows of *Menu* of the draft [e], groups with their pages under
/// them.
List<EditorMenuRow> menuRowsOf(ViewEditorState e) {
  final project = editorProjectOf(e);
  if (project == null) {
    return const [];
  }
  String title(String? page) => project.page(page ?? '')?.title ?? '$page';
  return [
    for (final (i, n) in project.nav.indexed) ...[
      EditorMenuRow(
        path: MenuPath(i),
        text: n.label ?? title(n.page),
        group: n.label != null,
        each: n.each,
        param: n.label == null
            ? project.page(n.page ?? '')?.params.keys.firstOrNull
            : null,
      ),
      for (final (j, c) in n.children.indexed)
        EditorMenuRow(
          path: MenuPath(i, j),
          text: title(c.page),
          group: false,
        ),
    ],
  ];
}
