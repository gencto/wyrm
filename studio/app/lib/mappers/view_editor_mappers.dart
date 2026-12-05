import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/decode/view_draft.dart';
import 'package:business/wyrm/decode/view_props.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:ui/charts/trend.dart';
import 'package:ui/pages/view_editor_page.dart';

import 'view_project_mappers.dart';

extension EditorWidthOf on ViewCellWidth {
  EditorWidth get tab => switch (this) {
    ViewCellWidth.desktop => .desktop,
    ViewCellWidth.tablet => .tablet,
    ViewCellWidth.phone => .phone,
  };
}

extension EditorWidthDomain on EditorWidth {
  ViewCellWidth get domain => switch (this) {
    EditorWidth.desktop => .desktop,
    EditorWidth.tablet => .tablet,
    EditorWidth.phone => .phone,
  };
}

/// What the builder draws of the draft being edited.
ViewEditorVm viewEditorVmOf(Selectors r, {required TrendFormat format}) {
  final e = r.viewEditor;
  final entry = e.entry;
  final draft = e.draft;
  final picked = draft != null && draft.parts.containsKey(e.selected)
      ? e.selected
      : null;
  final place = draft == null || picked == null
      ? null
      : cellPlaceOf(draft, picked, e.width);
  return ViewEditorVm(
    name: entry?.title ?? '',
    status: switch (entry) {
      null => '',
      final p => p.row.status.label(p.published?.number),
    },
    pages: [
      for (final p in e.pageInfos)
        EditorPageVm(
          id: p.id,
          title: p.title,
          elements: p.elements,
          grid: p.root == 'Grid',
          home: p.home,
          params: [
            for (final MapEntry(:key, :value) in p.params.entries)
              EditorParamVm(key, value),
          ],
        ),
    ],
    menu: [
      for (final m in e.menuRows)
        EditorMenuRowVm(
          path: m.path.text,
          text: m.text,
          group: m.group,
          nested: m.path.child != null,
          each: m.each,
          param: m.param,
        ),
    ],
    menuPicked: e.menuPicked,
    stageParam: e.stageParam,
    page: e.page,
    width: e.width.tab,
    layers: [
      if (draft != null)
        for (final l in layersOf(draft))
          EditorLayerVm(id: l.id, type: l.type, depth: l.depth),
    ],
    messages: e.lines,
    surfaceId: draft?.surfaceId ?? '',
    format: format,
    picked: draft == null || picked == null
        ? null
        : EditorPickedVm(
            id: picked,
            type: layersOf(draft).firstWhere((l) => l.id == picked).type,
            fields: [
              for (final f in propFieldsOf(draft, picked))
                EditorPropVm(name: f.name, text: f.text, bound: f.bound),
            ],
            columns: place?.columns,
            rows: place?.rows,
            root: picked == ViewPageDraft.root,
          ),
    canUndo: e.canUndo,
    canRedo: e.canRedo,
    reads: draft != null,
  );
}

/// What an act of *Menu* does to the draft.
extension EditorMenuEdit on EditorMenuAct {
  ViewMenuEdit get edit => switch (this) {
    EditorMenuAct.addPage => const MenuEditAddPage(),
    EditorMenuAct.earlier => const MenuEditMove(-1),
    EditorMenuAct.later => const MenuEditMove(1),
    EditorMenuAct.nest => const MenuEditNest(),
    EditorMenuAct.eachOn => const MenuEditEach(on: true),
    EditorMenuAct.eachOff => const MenuEditEach(on: false),
    EditorMenuAct.remove => const MenuEditRemove(),
  };
}
