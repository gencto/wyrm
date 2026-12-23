import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/artifacts/artifact_page.dart';
import 'package:business/wyrm/decode/view_action_form.dart';
import 'package:business/wyrm/decode/view_draft.dart';
import 'package:business/wyrm/decode/view_props.dart';
import 'package:business/wyrm/decode/view_rules_form.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:models/view_action_kind.dart';
import 'package:models/view_artifact.dart';
import 'package:models/view_compare.dart';
import 'package:models/view_part_state.dart';
import 'package:ui/artifacts/artifact_declaration.dart';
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
          html: p.html,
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
            action: switch (actionFormOf(draft, picked)) {
              null => null,
              final f => EditorActionVm(
                kind: switch (f.kind) {
                  null => .none,
                  ViewActionKind.set => .set,
                  ViewActionKind.invoke => .invoke,
                  ViewActionKind.open => .open,
                },
                key: f.key,
                value: f.value,
                action: f.action,
                page: f.page,
                confirm: f.confirm,
                enabledPath: f.enabledPath,
                enabledEquals: f.enabledEquals,
                asks: f.asks,
              ),
            },
            rules: switch (rulesFormOf(draft, picked)) {
              null => null,
              final f => EditorRulesVm(
                show: f.show.vm,
                rules: [
                  for (final r in f.rules)
                    EditorRuleVm(when: r.when.vm, state: r.state.chip),
                ],
                states: f.states,
              ),
            },
            box: switch (boxPlaceOf(draft, picked)) {
              null => null,
              final b => EditorBoxVm(
                x: b.x,
                y: b.y,
                w: b.w,
                h: b.h,
                percent: b.percent,
              ),
            },
            columns: place?.columns,
            rows: place?.rows,
            root: picked == ViewPageDraft.root,
          ),
    canUndo: e.canUndo,
    canRedo: e.canRedo,
    reads: draft != null,
    stageFile: e.stageArtifact?.file,
    artifact: switch (e.artifact) {
      null => null,
      final a => ArtifactDeclarationVm(
        file: a.file,
        reads: a.reads.unlockView,
        writes: a.writes.unlockView,
        queries: a.queries.unlockView,
        allow: _allowOf(a, e.file(a.file), site: r.views.artifactWrites),
      ),
    },
  );
}

/// Where the permission of [a], whose file is [html], stands on a site
/// whose switch is [site].
ArtifactAllow _allowOf(ViewArtifact a, String? html, {bool? site}) =>
    site == false
    ? .forbidden
    : html == null
    ? .noFile
    : a.writes.isEmpty
    ? .noWrites
    : a.allowWrites == null
    ? .off
    : artifactMayWrite(a, html)
    ? .on
    : .changed;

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

extension EditorActKindDomain on EditorActKind {
  /// Null: the part does nothing.
  ViewActionKind? get domain => switch (this) {
    EditorActKind.none => null,
    EditorActKind.set => .set,
    EditorActKind.invoke => .invoke,
    EditorActKind.open => .open,
  };
}

extension EditorActFieldDomain on EditorActField {
  ViewActionField get domain => switch (this) {
    EditorActField.key => .key,
    EditorActField.value => .value,
    EditorActField.action => .action,
    EditorActField.page => .page,
    EditorActField.confirm => .confirm,
    EditorActField.enabledPath => .enabledPath,
    EditorActField.enabledEquals => .enabledEquals,
  };
}

extension EditorCondOf on ViewConditionForm {
  EditorCondVm get vm => EditorCondVm(
    key: key,
    compare: switch (compare) {
      ViewCompare.equals => .equals,
      ViewCompare.not => .not,
      ViewCompare.above => .above,
      ViewCompare.below => .below,
    },
    value: value,
  );
}

extension EditorRuleStateOf on ViewPartState {
  EditorRuleState get chip => switch (this) {
    ViewPartState.normal => .normal,
    ViewPartState.on => .on,
    ViewPartState.warn => .warn,
    ViewPartState.alarm => .alarm,
    ViewPartState.off => .off,
  };
}

extension EditorCompareDomain on EditorCompare {
  ViewCompare get domain => switch (this) {
    EditorCompare.equals => .equals,
    EditorCompare.not => .not,
    EditorCompare.above => .above,
    EditorCompare.below => .below,
  };
}

extension EditorRuleStateDomain on EditorRuleState {
  ViewPartState get domain => switch (this) {
    EditorRuleState.normal => .normal,
    EditorRuleState.on => .on,
    EditorRuleState.warn => .warn,
    EditorRuleState.alarm => .alarm,
    EditorRuleState.off => .off,
  };
}

/// What an edit of *Rules* does to the draft.
extension EditorRuleEditDomain on EditorRuleEdit {
  ViewRuleEdit get edit => switch (this) {
    EditorRuleKey(:final at, :final text) => RuleEditKey(at, text),
    EditorRuleCompare(:final at, :final compare) => RuleEditCompare(
      at,
      compare.domain,
    ),
    EditorRuleValue(:final at, :final text) => RuleEditValue(at, text),
    EditorRuleStated(:final at, :final state) => RuleEditState(
      at,
      state.domain,
    ),
    EditorRuleAdd() => const RuleEditAdd(),
    EditorRuleRemove(:final at) => RuleEditRemove(at),
  };
}

/// What an edit of the picked part's place does to the draft.
extension EditorPlaceEditDomain on EditorPlaceEdit {
  ViewEdit get edit => switch (this) {
    EditorPlaceColumns(:final columns) => ViewEditCell(columns: columns),
    EditorPlaceRows(:final rows) => ViewEditCell(rows: rows),
    EditorPlaceBox(:final side, :final value) => switch (side) {
      .x => ViewEditBox(x: value),
      .y => ViewEditBox(y: value),
      .w => ViewEditBox(w: value),
      .h => ViewEditBox(h: value),
    },
    EditorPlaceDrag(:final id, :final x, :final y, :final w, :final h) =>
      ViewEditBox(of: id, x: x, y: y, w: w, h: h),
  };
}
