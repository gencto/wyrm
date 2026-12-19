// The views builder (board *Editor · grid page*): add from the palette,
// pick on the stage and in Layers, the grid cell, a property, undo, a page.
import 'package:app/connectors/view_editor_page_connector.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/wyrm/decode/view_draft.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_project_template.dart';
import 'package:storage/storage.dart';
import 'package:ui/pages/view_editor_page.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/view_canvas.dart';
import 'package:ui/views/view_grid.dart';

import '../../business/test/support/fake_wyrm.dart';
import '../../business/test/support/view_samples.dart';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<Store<AppState>> pump(WidgetTester tester) async {
    final store = fakeStore(
      settings: InMemoryKeyValueStorage(),
      clock: () => DateTime.utc(2026, 12, 5, 10),
    );
    await tester.runAsync(
      () => store.dispatchAndWait(
        CreateViewProjectAction(const ViewProjectMeta(title: 'Pump station')),
      ),
    );
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1600, 1000);
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      StoreProvider(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          home: const ViewEditorPageConnector(id: 'pump-station'),
        ),
      ),
    );
    await settle(tester);
    return store;
  }

  ViewEditorVm vm(WidgetTester tester) =>
      tester.widget<ViewEditorPage>(find.byType(ViewEditorPage)).vm;

  testWidgets('a page, parts from the palette, a cell and a property', (
    tester,
  ) async {
    final store = await pump(tester);
    expect(vm(tester).name, 'Pump station');
    expect(vm(tester).pages.single.title, 'Overview');

    // A dashboard page: the grid is its root.
    await tester.tap(find.text('Pages'));
    await tester.pump();
    await tester.tap(find.text('+ Page'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey('name-dialog-field')),
      'Trends',
    );
    await tester.pump();
    await tester.tap(find.text('Add'));
    await settle(tester);
    expect(vm(tester).page, 'trends');
    expect(find.byType(ViewGrid), findsOneWidget);

    await tester.tap(find.text('Elements'));
    await tester.pump();
    await tester.tap(find.text('Value'));
    await settle(tester);
    await tester.tap(find.text('Trend'));
    await settle(tester);
    expect(vm(tester).picked?.id, 'trend1');
    expect(vm(tester).picked?.columns, 8);
    expect(find.byKey(const ValueKey('cell-1')), findsOneWidget);

    // The stepper widens the cell; Undo takes it back.
    await tester.tap(find.text('+').first);
    await settle(tester);
    expect(vm(tester).picked?.columns, 9);
    await tester.tap(find.text('Undo'));
    await settle(tester);
    expect(vm(tester).picked?.columns, 8);

    // A press on the stage picks the part under it.
    await tester.tapAt(
      tester.getCenter(find.byKey(const ValueKey('cell-0'))),
    );
    await settle(tester);
    expect(vm(tester).picked?.id, 'value1');
    expect(vm(tester).picked?.type, 'Value');

    // The Bind button stands beside its field, as in the flow inspector
    // (seen live 2026-12-05: inside the field it was stretched).
    final bind = tester.getSize(find.byKey(const ValueKey('bind-label')));
    expect(bind.width, 28);
    expect(bind.height, lessThanOrEqualTo(40));

    // A key typed into a property binds it.
    final label = find.widgetWithText(TextField, 'label');
    await tester.enterText(label, 'Flow');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await settle(tester);
    final value = find.widgetWithText(TextField, 'value');
    await tester.enterText(value, 'wy/plant/downstream/s7/plc1/cpu/temp');
    await tester.testTextInput.receiveAction(TextInputAction.done);
    await settle(tester);
    final part = SelectViewEditor(store.state).draft!.parts['value1']!.raw;
    expect(part['label'], 'Flow');
    expect(part['value'], {'path': '/wy/plant/downstream/s7/plc1/cpu/temp'});
    expect(
      vm(tester).picked!.fields.firstWhere((f) => f.name == 'value').bound,
      isTrue,
    );

    // Layers picks too; Remove takes the part away.
    await tester.tap(find.text('Layers'));
    await tester.pump();
    await tester.tap(find.text('trend1'));
    await settle(tester);
    expect(vm(tester).picked?.id, 'trend1');
    await tester.tap(find.byTooltip('Remove element').first);
    await settle(tester);
    expect(
      [for (final l in layersOf(SelectViewEditor(store.state).draft!)) l.id],
      ['root', 'value1'],
    );
  });

  testWidgets('the menu: a group, the page into it, and out again', (
    tester,
  ) async {
    final store = await pump(tester);
    String menu() => [
      for (final m in vm(tester).menu) '${m.nested ? '  ' : ''}${m.text}',
    ].join('|');

    await tester.tap(find.text('Pages'));
    await tester.pump();
    final page = vm(tester).pages.single;
    expect((page.title, page.home, page.grid), ('Overview', true, false));
    expect(find.text('1 element · the first page'), findsOneWidget);

    await tester.tap(find.text('Menu'));
    await tester.pump();
    expect(menu(), 'Overview');

    await tester.tap(find.text('+ Group'));
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey('name-dialog-field')),
      'Station',
    );
    await tester.pump();
    await tester.tap(find.text('Add'));
    await settle(tester);
    expect(menu(), 'Overview|Station');
    expect(vm(tester).menuPicked, '1');

    // The page on the stage goes into the picked group.
    await tester.tap(find.text('+ This page'));
    await settle(tester);
    expect(menu(), 'Overview|Station|  Overview');
    expect(vm(tester).menuPicked, '1/0');

    await tester.tap(find.byTooltip('Out of its group'));
    await settle(tester);
    expect(menu(), 'Overview|Station|Overview');

    await tester.tap(find.byTooltip('Remove'));
    await settle(tester);
    expect(menu(), 'Overview|Station');
    expect(SelectViewEditor(store.state).menuPicked, isNull);
  });

  testWidgets('On press: a button sets a value and asks first', (
    tester,
  ) async {
    final store = await pump(tester);
    await tester.tap(find.text('Button'));
    await settle(tester);
    expect(vm(tester).picked?.action?.kind, EditorActKind.none);

    await tester.ensureVisible(find.text('Set a value'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Set a value'));
    await settle(tester);
    expect(vm(tester).picked?.action?.value, r'$value');

    Future<void> type(String label, String text) async {
      final field = find.widgetWithText(TextField, label);
      await tester.ensureVisible(field);
      await tester.pumpAndSettle();
      await tester.enterText(field, text);
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await settle(tester);
    }

    await type('Key', 'wy/plant/downstream/s7/plc1/cpu/mw');
    await type('Value', '0');
    await type('Ask first', 'Reset the marker word?');

    final part = SelectViewEditor(store.state).draft!.parts['button1']!.raw;
    expect(part['action'], {
      'event': {
        'name': 'wyrm.set',
        'context': {'key': 'wy/plant/downstream/s7/plc1/cpu/mw', 'value': 0},
      },
    });
    expect(part['confirm'], 'Reset the marker word?');

    await tester.ensureVisible(find.text('Nothing'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Nothing'));
    await settle(tester);
    expect(
      SelectViewEditor(
        store.state,
      ).draft!.parts['button1']!.raw.containsKey('action'),
      isFalse,
    );
  });

  testWidgets('Rules: show when, and a rule that gives a state', (
    tester,
  ) async {
    final store = await pump(tester);
    await tester.tap(find.text('Value'));
    await settle(tester);
    final rules = vm(tester).picked!.rules!;
    expect((rules.show.key, rules.rules.length, rules.states), ('', 0, true));

    Future<void> type(String key, String text) async {
      final field = find.descendant(
        of: find.byKey(ValueKey('value1/$key')),
        matching: find.byType(TextField),
      );
      await tester.ensureVisible(field);
      await tester.pumpAndSettle();
      await tester.enterText(field, text);
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await settle(tester);
    }

    Future<void> press(Finder chip) async {
      await tester.ensureVisible(chip);
      await tester.pumpAndSettle();
      await tester.tap(chip);
      await settle(tester);
    }

    Map<Object?, Object?> part() =>
        SelectViewEditor(store.state).draft!.parts['value1']!.raw;

    // The comparison is asked for once there is a key.
    expect(find.byKey(const ValueKey('value1/show/value')), findsNothing);
    await type('show/key', 'wy/plant/downstream/s7/plc1/cpu/run');
    await type('show/value', 'true');
    expect(part()['showWhen'], {
      'path': '/wy/plant/downstream/s7/plc1/cpu/run',
      'equals': true,
    });

    await press(find.text('+ Rule'));
    expect(vm(tester).picked!.rules!.rules.single.state, EditorRuleState.alarm);
    await type('rule0/key', 'wy/plant/downstream/s7/plc1/cpu/temp');
    await press(find.text('>').last);
    await type('rule0/value', '80');
    await press(find.byKey(const ValueKey('rule0-warn')));
    expect(part()['rules'], [
      {
        'when': {'path': '/wy/plant/downstream/s7/plc1/cpu/temp', 'above': 80},
        'state': 'warn',
      },
    ]);
    expect(tester.takeException(), isNull);

    await press(find.byTooltip('Remove rule'));
    expect(part().containsKey('rules'), isFalse);

    // The page's root is always shown: it has no rules.
    await tester.tap(find.text('Layers'));
    await tester.pump();
    await tester.tap(find.text('root').first);
    await settle(tester);
    expect(vm(tester).picked?.id, 'root');
    expect(vm(tester).picked?.rules, isNull);
  });

  testWidgets('a mimic page: a canvas, a part placed by its box', (
    tester,
  ) async {
    final store = await pump(tester);
    await tester.tap(find.text('Pages'));
    await tester.pump();
    await tester.tap(find.text('+ Mimic page'));
    await tester.pumpAndSettle();
    expect(find.textContaining('A mimic page'), findsOneWidget);
    await tester.enterText(
      find.byKey(const ValueKey('name-dialog-field')),
      'Mimic',
    );
    await tester.pump();
    await tester.tap(find.text('Add'));
    await settle(tester);
    expect(vm(tester).page, 'mimic');
    expect(find.byType(ViewCanvas), findsOneWidget);

    await tester.tap(find.text('Elements'));
    await tester.pump();
    await tester.tap(find.text('Value'));
    await settle(tester);
    final picked = vm(tester).picked!;
    expect(picked.columns, isNull, reason: 'no cell on a canvas');
    expect(
      (picked.box!.x, picked.box!.y, picked.box!.w, picked.box!.h),
      (24, 24, 220, 96),
    );
    expect(find.text('PLACE ON THE CANVAS'), findsOneWidget);
    expect(find.text('PLACE ON THE GRID'), findsNothing);

    Future<void> type(String side, String text) async {
      final field = find.descendant(
        of: find.byKey(ValueKey('value1/box/$side')),
        matching: find.byType(TextField),
      );
      await tester.enterText(field, text);
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await settle(tester);
    }

    await type('x', '400');
    await type('w', '300');
    // What is no number changes nothing.
    await type('y', 'top');
    expect(boxOf(SelectViewEditor(store.state).draft!, 'value1')!.raw, {
      'x': 400,
      'y': 24,
      'w': 300,
      'h': 96,
    });
    // The part is where its box says, in the sheet's scale.
    final sheet = tester.getRect(find.byType(ViewCanvas));
    final scale = sheet.width / 1280;
    final part = tester.getRect(find.byKey(const ValueKey('box-0')));
    expect((part.left - sheet.left) / scale, closeTo(400, 0.5));
    expect(part.width / scale, closeTo(300, 0.5));

    // Dragged on the stage: 160 units along, 80 down, on the step of 8.
    Future<void> drag(String key, Offset units) async {
      final g = await tester.startGesture(
        tester.getCenter(find.byKey(ValueKey(key))),
        kind: PointerDeviceKind.mouse,
      );
      await g.moveBy(units * scale / 2);
      await g.moveBy(units * scale / 2);
      await g.up();
      await settle(tester);
    }

    await drag('drag-value1', const Offset(160, 80));
    Map<Object?, Object?> box() =>
        boxOf(SelectViewEditor(store.state).draft!, 'value1')!.raw;
    expect(box(), {'x': 560, 'y': 104, 'w': 300, 'h': 96});
    expect(vm(tester).picked!.id, 'value1');
    // The handle in the corner of the picked part changes its size.
    await drag('size-value1', const Offset(-100, 48));
    expect(box(), {'x': 560, 'y': 104, 'w': 200, 'h': 144});
    final moved = tester.getRect(find.byKey(const ValueKey('box-0')));
    expect((moved.left - sheet.left) / scale, closeTo(560, 0.5));
    expect(moved.height / scale, closeTo(144, 0.5));
    // One undo, one drag.
    await tester.tap(find.text('Undo'));
    await settle(tester);
    expect(box(), {'x': 560, 'y': 104, 'w': 300, 'h': 96});
    expect(tester.takeException(), isNull);
  });

  testWidgets('a page with a variable in the menu: its switch has room', (
    tester,
  ) async {
    // Seen live 2026-12-05: "One item per {device}" beside the row's small
    // buttons overflowed the side.
    final store = fakeStore(settings: InMemoryKeyValueStorage());
    await tester.runAsync(
      () => store.dispatchAndWait(
        CreateViewProjectAction(
          const ViewProjectMeta(title: 'North plant'),
          template: ViewProjectTemplate.demoPlant,
          bundle: SampleBundle(),
        ),
      ),
    );
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1600, 1000);
    addTearDown(tester.view.reset);
    // The trend's legend overflows with the test's wide font (a known
    // limit, docs/studio.md §7.9); every other overflow fails the test.
    final report = FlutterError.onError;
    FlutterError.onError = (details) {
      if (!'$details'.contains('charts/trend.dart')) {
        report?.call(details);
      }
    };
    addTearDown(() => FlutterError.onError = report);
    await tester.pumpWidget(
      StoreProvider(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          home: const ViewEditorPageConnector(id: 'north-plant'),
        ),
      ),
    );
    await settle(tester);
    await tester.tap(find.text('Pages'));
    await tester.pump();
    await tester.tap(find.text('Device {device}'));
    await settle(tester);
    await tester.tap(find.text('Menu'));
    await tester.pump();
    await tester.tap(find.text('+ This page'));
    await settle(tester);

    expect(vm(tester).menuPicked, '2');
    expect(find.text('One item per {device}'), findsOneWidget);
    await tester.tap(find.text('One item per {device}'));
    await settle(tester);
    expect(vm(tester).menu.last.each, 'device');
    expect(find.text('One item only'), findsOneWidget);
  });
}

/// The edits save through async storage: real time for it, then frames.
Future<void> settle(WidgetTester tester) async {
  for (var i = 0; i < 3; i++) {
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 5)),
    );
    await tester.pump();
  }
}
