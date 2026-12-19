// The views builder's draft (docs/design/specs/views-builder.md, phase 5):
// edits, undo and redo, pages, and the save that follows each edit.
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/view_editor/actions/close_view_editor_action.dart';
import 'package:business/redux/view_editor/actions/edit_view_draft_action.dart';
import 'package:business/redux/view_editor/actions/open_view_editor_action.dart';
import 'package:business/redux/view_editor/actions/select_view_part_action.dart';
import 'package:business/redux/view_editor/actions/set_view_editor_page_action.dart';
import 'package:business/redux/view_editor/actions/set_view_editor_width_action.dart';
import 'package:business/redux/view_editor/actions/undo_view_edit_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/wyrm/decode/view_doc.dart';
import 'package:business/wyrm/decode/view_draft.dart';
import 'package:business/wyrm/decode/view_props.dart';
import 'package:business/wyrm/decode/view_rules_form.dart';
import 'package:business/wyrm/views/view_editor.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/json_value.dart';
import 'package:models/view_compare.dart';
import 'package:models/view_part_state.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_project_status.dart';
import 'package:storage/storage.dart';

import 'support/fake_wyrm.dart';

void main() {
  late InMemoryKeyValueStorage settings;

  Future<Store<AppState>> editor() async {
    settings = InMemoryKeyValueStorage();
    final store = fakeStore(
      settings: settings,
      clock: () => DateTime.utc(2026, 12, 5, 10),
    );
    await store.dispatchAndWait(
      CreateViewProjectAction(const ViewProjectMeta(title: 'Pump station')),
    );
    await store.dispatchAndWait(OpenViewEditorAction('pump-station'));
    return store;
  }

  Future<void> edit(Store<AppState> store, ViewEdit e) =>
      store.dispatchAndWait(EditViewDraftAction(e));

  SelectViewEditor of(Store<AppState> store) => SelectViewEditor(store.state);

  List<String> onPage(Store<AppState> store) => [
    for (final l in layersOf(of(store).draft!)) l.id,
  ];

  test('opens on the home page of the draft', () async {
    final store = await editor();
    expect(of(store).project, 'pump-station');
    expect(of(store).pages.map((p) => p.id), ['overview']);
    expect(of(store).page, 'overview');
    expect(onPage(store), ['root', 'title']);

    await store.dispatchAndWait(OpenViewEditorAction('gone'));
    expect(of(store).project, 'pump-station');
  });

  test('a part is added to the picked container, picked, and saved', () async {
    final store = await editor();
    await edit(store, const ViewEditAdd('Card'));
    expect(of(store).selected, 'card1');
    await edit(store, const ViewEditAdd('Lamp'));
    expect(onPage(store), ['root', 'title', 'card1', 'lamp1']);
    expect(of(store).selected, 'lamp1');

    final kept = (await ViewProjects(settings).read('pump-station'))!;
    final doc = parseViewDoc(kept.docs['overview.a2ui.jsonl']!);
    expect(doc.components.keys, containsAll(['card1', 'lamp1']));
    expect(doc.faults, isEmpty);
  });

  test('undo and redo walk the edits; a new edit ends redo', () async {
    final store = await editor();
    await edit(store, const ViewEditAdd('Value'));
    await edit(store, const ViewEditAdd('Lamp'));
    expect(onPage(store), ['root', 'title', 'value1', 'lamp1']);

    await store.dispatchAndWait(UndoViewEditAction());
    expect(onPage(store), ['root', 'title', 'value1']);
    expect(of(store).selected, isNull);
    expect((of(store).canUndo, of(store).canRedo), (true, true));

    await store.dispatchAndWait(UndoViewEditAction(redo: true));
    expect(onPage(store), ['root', 'title', 'value1', 'lamp1']);

    await store.dispatchAndWait(UndoViewEditAction());
    await edit(store, const ViewEditAdd('Button'));
    expect(of(store).canRedo, isFalse);
    expect(onPage(store), ['root', 'title', 'value1', 'button1']);

    final kept = (await ViewProjects(settings).read('pump-station'))!;
    expect(
      parseViewDoc(kept.docs['overview.a2ui.jsonl']!).components.keys,
      isNot(contains('lamp1')),
    );
  });

  test('move, property and remove act on the picked part', () async {
    final store = await editor();
    await edit(store, const ViewEditAdd('Value'));
    await edit(store, const ViewEditMove(-1));
    expect(onPage(store), ['root', 'value1', 'title']);

    await edit(store, const ViewEditProp('label', JsonText('Flow')));
    expect(of(store).draft!.parts['value1']!.raw['label'], 'Flow');
    final same = store.state;
    await edit(store, const ViewEditProp('label', JsonText('Flow')));
    expect(identical(store.state.viewEditor, same.viewEditor), isTrue);

    await edit(store, const ViewEditRemove());
    expect(onPage(store), ['root', 'title']);
    expect(of(store).selected, isNull);
    final before = store.state.viewEditor;
    await edit(store, const ViewEditRemove());
    expect(identical(store.state.viewEditor, before), isTrue);
  });

  test('a mimic page: a canvas, parts with boxes, the order', () async {
    final store = await editor();
    await edit(store, const ViewEditAddPage('Mimic', canvas: true));
    expect(of(store).page, 'mimic');
    expect(of(store).pageInfos.last.root, 'Canvas');

    await edit(store, const ViewEditAdd('Symbol'));
    await edit(store, const ViewEditAdd('Value'));
    expect(onPage(store), ['root', 'symbol1', 'value1']);
    final draft = of(store).draft!;
    expect(cellPlaceOf(draft, 'value1', ViewCellWidth.desktop), isNull);
    var box = boxPlaceOf(draft, 'value1')!;
    expect((box.x, box.y, box.w, box.h), (48, 48, 220, 96));

    await edit(store, const ViewEditBox(x: 300, y: 120));
    await edit(store, const ViewEditBox(w: 180));
    box = boxPlaceOf(of(store).draft!, 'value1')!;
    expect((box.x, box.y, box.w, box.h), (300, 120, 180, 96));

    // Behind the symbol: its box goes with it.
    await edit(store, const ViewEditMove(-1));
    expect(onPage(store), ['root', 'value1', 'symbol1']);
    expect(boxPlaceOf(of(store).draft!, 'value1')!.x, 300);

    // The sheet's own size is a property of the root.
    store.dispatchSync(SelectViewPartAction('root'));
    await edit(store, ViewEditProp.typed('width', '1920'));
    expect(of(store).draft!.parts['root']!.raw['width'], 1920);

    // A part of a column has no box: nothing changes.
    store.dispatchSync(SetViewEditorPageAction('overview'));
    expect(of(store).page, 'overview');
    store.dispatchSync(SelectViewPartAction('title'));
    final same = store.state.viewEditor;
    await edit(store, const ViewEditBox(x: 10));
    expect(identical(store.state.viewEditor, same), isTrue);
  });

  test('a shape and a pipe on a mimic: what they start with, their forms, '
      'and a state by rule', () async {
    final store = await editor();
    await edit(store, const ViewEditAddPage('Mimic', canvas: true));
    await edit(store, const ViewEditAdd('Shape'));
    await edit(store, const ViewEditAdd('Pipe'));
    final draft = of(store).draft!;
    expect(draft.parts['shape1']!.raw['kind'], 'rect');
    expect(draft.parts['pipe1']!.raw['route'], 'h');
    final shape = boxPlaceOf(draft, 'shape1')!;
    expect((shape.w, shape.h), (160, 96));
    final pipe = boxPlaceOf(draft, 'pipe1')!;
    expect((pipe.w, pipe.h), (200, 24));

    expect([for (final f in propFieldsOf(draft, 'shape1')) f.name], ['kind']);
    expect(
      [for (final f in propFieldsOf(draft, 'pipe1')) f.name],
      ['route', 'flow'],
    );
    // A route is a word; a key typed into `flow` binds it.
    await edit(store, ViewEditProp.typed('route', 'ne'));
    await edit(
      store,
      ViewEditProp.typed('flow', 'wy/plant/downstream/modbus/plc1/run'),
    );
    final raw = of(store).draft!.parts['pipe1']!.raw;
    expect(raw['route'], 'ne');
    expect(raw['flow'], {'path': '/wy/plant/downstream/modbus/plc1/run'});

    // Both take a state from a rule; a symbol's form has its level.
    expect(rulesFormOf(of(store).draft!, 'shape1')!.states, isTrue);
    expect(rulesFormOf(of(store).draft!, 'pipe1')!.states, isTrue);
    await edit(store, const ViewEditAdd('Symbol'));
    expect(
      [for (final f in propFieldsOf(of(store).draft!, 'symbol1')) f.name],
      contains('level'),
    );
  });

  test('a stack: boxes in percent; a picture fills it; a drag names its '
      'part', () async {
    final store = await editor();
    await edit(store, const ViewEditAdd('Stack'));
    expect(of(store).selected, 'stack1');
    await edit(store, const ViewEditAdd('Image'));
    expect(of(store).draft!.parts['image1']!.raw['src'], '');
    var box = boxPlaceOf(of(store).draft!, 'image1')!;
    expect((box.x, box.y, box.w, box.h, box.percent), (0, 0, 100, 100, true));

    store.dispatchSync(SelectViewPartAction('stack1'));
    await edit(store, const ViewEditAdd('Value'));
    box = boxPlaceOf(of(store).draft!, 'value1')!;
    expect((box.x, box.y, box.w, box.h), (8, 8, 30, 20));

    // Percent: a corner stays inside the area, a side is 1 to 100.
    await edit(store, const ViewEditBox(x: 250, w: 0, h: 400));
    box = boxPlaceOf(of(store).draft!, 'value1')!;
    expect((box.x, box.y, box.w, box.h), (99, 8, 1, 100));

    // A drag on the stage: the box of the part it names, which is picked
    // whatever was picked before.
    store.dispatchSync(SelectViewPartAction('title'));
    await edit(
      store,
      const ViewEditBox(of: 'value1', x: 40, y: 50, w: 20, h: 10),
    );
    expect(of(store).selected, 'value1');
    box = boxPlaceOf(of(store).draft!, 'value1')!;
    expect((box.x, box.y, box.w, box.h), (40, 50, 20, 10));
    expect(of(store).draft!.parts['stack1']!.raw['boxes'], [
      {'x': 0, 'y': 0, 'w': 100, 'h': 100},
      {'x': 40, 'y': 50, 'w': 20, 'h': 10},
    ]);

    // The same box again, and a part that has no box: nothing changes.
    final same = store.state.viewEditor;
    await edit(
      store,
      const ViewEditBox(of: 'value1', x: 40, y: 50, w: 20, h: 10),
    );
    await edit(store, const ViewEditBox(of: 'title', x: 1));
    await edit(store, const ViewEditBox(of: 'nothing', x: 1));
    expect(identical(store.state.viewEditor, same), isTrue);

    // The document the stack writes reads without a fault.
    final kept = (await ViewProjects(settings).read('pump-station'))!;
    expect(parseViewDoc(kept.docs['overview.a2ui.jsonl']!).faults, isEmpty);
  });

  test('rules: show when, a rule added, stated and removed', () async {
    final store = await editor();
    await edit(store, const ViewEditAdd('Value'));
    Map<Object?, Object?> part() => of(store).draft!.parts['value1']!.raw;

    await edit(store, const RuleEditKey(null, 'wy/plant/a/run'));
    await edit(store, const RuleEditValue(null, 'true'));
    expect(part()['showWhen'], {'path': '/wy/plant/a/run', 'equals': true});

    await edit(store, const RuleEditAdd());
    await edit(store, const RuleEditKey(0, 'wy/plant/a/temp'));
    await edit(store, const RuleEditCompare(0, ViewCompare.above));
    await edit(store, const RuleEditValue(0, '80'));
    await edit(store, const RuleEditState(0, ViewPartState.warn));
    expect(part()['rules'], [
      {
        'when': {'path': '/wy/plant/a/temp', 'above': 80},
        'state': 'warn',
      },
    ]);

    // A rule that is not there, and a rule on a part that takes none:
    // nothing changes.
    final same = store.state.viewEditor;
    await edit(store, const RuleEditState(3, ViewPartState.off));
    await edit(store, const RuleEditRemove(3));
    await edit(store, const RuleEditKey(3, 'wy/x'));
    expect(identical(store.state.viewEditor, same), isTrue);

    await edit(store, const RuleEditRemove(0));
    await edit(store, const RuleEditKey(null, ''));
    expect(part().containsKey('rules'), isFalse);
    expect(part().containsKey('showWhen'), isFalse);

    // Undo brings the condition back.
    await store.dispatchAndWait(UndoViewEditAction());
    expect(part()['showWhen'], isNotNull);

    await edit(store, const ViewEditAdd('Button'));
    final before = store.state.viewEditor;
    await edit(store, const RuleEditAdd());
    expect(identical(store.state.viewEditor, before), isTrue);
  });

  test('a new page is a grid; its cells are set at the stage width', () async {
    final store = await editor();
    await edit(store, const ViewEditAddPage('Trends'));
    expect(of(store).pages.map((p) => p.id), ['overview', 'trends']);
    expect(of(store).page, 'trends');
    expect(onPage(store), ['root']);

    await edit(store, const ViewEditAdd('Trend'));
    store.dispatchSync(SetViewEditorWidthAction(.tablet));
    await edit(store, const ViewEditCell(columns: 12, rows: 3));
    expect(cellOf(of(store).draft!, 'trend1')!.raw, {
      'w': 8,
      'tablet': 12,
      'h': 3,
    });

    await edit(store, const ViewEditAddPage('Trends'));
    expect(of(store).pages.map((p) => p.id).last, 'trends-2');

    store.dispatchSync(SetViewEditorPageAction('overview'));
    expect(of(store).page, 'overview');
    expect(of(store).selected, isNull);

    final entry = store.state.views.projects.single;
    expect(entry.pages, ['Overview', 'Trends', 'Trends']);
  });

  test('an edit after a publish marks the draft changed', () async {
    final store = await editor();
    await store.dispatchAndWait(PublishViewProjectAction('pump-station'));
    await edit(store, const ViewEditAdd('Value'));
    expect(
      store.state.views.projects.single.status,
      ViewProjectStatus.draftChanged,
    );
  });

  test('a pick and leaving the builder', () async {
    final store = await editor();
    store.dispatchSync(SelectViewPartAction('title'));
    expect(of(store).selected, 'title');
    store.dispatchSync(CloseViewEditorAction());
    expect(of(store).project, isNull);
    expect(of(store).draft, isNull);
  });
}
