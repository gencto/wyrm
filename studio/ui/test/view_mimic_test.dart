// The parts of a mimic (docs/design/specs/genui-views.md §3.7): the
// symbols, `Shape` and `Pipe`; and the guides of a drag on the builder's
// stage (docs/design/specs/views-builder.md, phase 9).
import 'dart:convert';

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/catalog/wyrm_catalog.dart';
import 'package:ui/views/view_edit_scope.dart';
import 'package:ui/views/view_pipe.dart';
import 'package:ui/views/view_shape.dart';
import 'package:ui/views/view_style.dart';
import 'package:ui/views/view_surface.dart';
import 'package:ui/views/view_symbol.dart';

import 'frames/fixed_trend_format.dart';

const _key = 'wy/plant/downstream/modbus/plc1/level';

/// A canvas of 1000 × 500 with [parts] on it, each in its box.
List<String> _doc(List<(Map<String, Object?>, Map<String, int>)> parts) => [
  jsonEncode({
    'version': 'v0.9',
    'createSurface': {'surfaceId': 'm', 'catalogId': 'wyrm:views/0.1'},
  }),
  jsonEncode({
    'version': 'v0.9',
    'updateComponents': {
      'surfaceId': 'm',
      'components': [
        {
          'id': 'root',
          'component': 'Canvas',
          'width': 1000,
          'height': 500,
          'children': [for (final (i, _) in parts.indexed) 'p$i'],
          'boxes': [for (final (_, box) in parts) box],
        },
        for (final (i, (part, _)) in parts.indexed) {'id': 'p$i', ...part},
      ],
    },
  }),
];

Map<String, int> _box(int x, int y, int w, int h) => {
  'x': x,
  'y': y,
  'w': w,
  'h': h,
};

Widget _app(
  List<String> doc, {
  Map<String, Object?> data = const {},
  String? picked,
  ValueChanged<ViewBoxMove>? onBox,
}) => MaterialApp(
  theme: darkTheme(),
  home: Scaffold(
    body: Align(
      alignment: .topLeft,
      child: SizedBox(
        width: 800,
        child: ViewSurface(
          surfaceId: 'm',
          messages: doc,
          data: data,
          density: ViewDensity.desktop,
          padding: EdgeInsets.zero,
          format: FixedTrendFormat(
            locale: 'test',
            clockOf: (t) => '12:00',
            clockSecondsOf: (t) => '12:00:00',
            dayOf: (t) => 'Thu 12 Nov',
            weekdayOf: (t) => 'Thu',
          ),
          onAction: (_) {},
          confirm: (_, _) async => true,
          picked: picked,
          onPick: onBox == null ? null : (_) {},
          onBox: onBox,
        ),
      ),
    ),
  ),
);

void main() {
  setUpAll(() => S.load(const Locale('en')));

  setUp(() {
    final view =
        TestWidgetsFlutterBinding.ensureInitialized()
            .platformDispatcher
            .views
            .first
          ..physicalSize = const Size(1000, 800)
          ..devicePixelRatio = 1;
    addTearDown(view.reset);
  });

  testWidgets('a tank shows its level and no word; a valve is open or '
      'closed; a motor and a fan run', (tester) async {
    await tester.pumpWidget(
      _app(
        _doc([
          (
            {
              'component': 'Symbol',
              'kind': 'tank',
              'level': {'path': '/$_key'},
            },
            _box(0, 0, 100, 120),
          ),
          (
            {'component': 'Symbol', 'kind': 'valve', 'running': true},
            _box(200, 0, 160, 80),
          ),
          (
            {'component': 'Symbol', 'kind': 'valve', 'running': false},
            _box(400, 0, 160, 80),
          ),
          (
            {'component': 'Symbol', 'kind': 'motor', 'running': true},
            _box(0, 200, 160, 80),
          ),
          (
            {'component': 'Symbol', 'kind': 'fan', 'fault': true},
            _box(200, 200, 160, 80),
          ),
        ]),
        data: const {'/$_key': 40},
      ),
    );
    await tester.pump();

    expect(tester.takeException(), isNull);
    final vms = [
      for (final s in tester.widgetList<ViewSymbol>(find.byType(ViewSymbol)))
        (s.vm.kind, s.vm.state, s.vm.word, s.vm.level),
    ];
    expect(vms, [
      (SymbolKind.tank, ViewState.normal, '', 0.4),
      (SymbolKind.valve, ViewState.on, 'open', null),
      (SymbolKind.valve, ViewState.off, 'closed', null),
      (SymbolKind.motor, ViewState.on, 'running', null),
      (SymbolKind.fan, ViewState.alarm, 'fault', null),
    ]);
    // Without words the drawing takes the box: its shorter side, in the
    // sheet's own units (the sheet is scaled as a whole).
    final tank = find.descendant(
      of: find.byType(ViewSymbol).first,
      matching: find.byType(CustomPaint),
    );
    expect(tester.getSize(tank), const Size.square(100));
    // Beside words it takes half of the box's width.
    final valve = find.descendant(
      of: find.byType(ViewSymbol).at(1),
      matching: find.byType(CustomPaint),
    );
    expect(tester.getSize(valve), const Size.square(80));
  });

  testWidgets('a shape fills its box; a rule gives it a state', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        _doc([
          ({'component': 'Shape'}, _box(0, 0, 200, 100)),
          (
            {
              'component': 'Shape',
              'kind': 'ellipse',
              'rules': [
                {
                  'when': {'path': '/$_key', 'above': 30},
                  'state': 'alarm',
                },
              ],
            },
            _box(300, 0, 100, 100),
          ),
        ]),
        data: const {'/$_key': 40},
      ),
    );
    await tester.pump();

    expect(tester.takeException(), isNull);
    final shapes = tester
        .widgetList<ViewShape>(find.byType(ViewShape))
        .toList();
    expect(
      [for (final s in shapes) (s.vm.kind, s.vm.state)],
      [(ShapeKind.rect, null), (ShapeKind.ellipse, ViewState.alarm)],
    );
    expect(
      tester.getSize(find.byType(ViewShape).first),
      const Size(200, 100),
    );
  });

  testWidgets('a pipe is coloured by its flow, and a rule wins', (
    tester,
  ) async {
    await tester.pumpWidget(
      _app(
        _doc([
          ({'component': 'Pipe'}, _box(0, 0, 200, 24)),
          (
            {'component': 'Pipe', 'route': 'ne', 'flow': true},
            _box(0, 100, 100, 100),
          ),
          (
            {'component': 'Pipe', 'route': 'v', 'flow': false},
            _box(300, 0, 24, 200),
          ),
          (
            {
              'component': 'Pipe',
              'flow': true,
              'rules': [
                {
                  'when': {'path': '/$_key', 'above': 30},
                  'state': 'warn',
                },
              ],
            },
            _box(400, 0, 200, 24),
          ),
        ]),
        data: const {'/$_key': 40},
      ),
    );
    await tester.pump();

    expect(tester.takeException(), isNull);
    expect(
      [
        for (final p in tester.widgetList<ViewPipe>(find.byType(ViewPipe)))
          (p.vm.route, p.vm.state),
      ],
      [
        (null, null),
        (PipeRoute.topRight, ViewState.on),
        (PipeRoute.down, ViewState.off),
        (null, ViewState.warn),
      ],
    );
  });

  test('the catalog checks Shape and Pipe strictly', () {
    final schemas = wyrmCatalogSchemas();
    for (final part in ['Shape', 'Pipe']) {
      expect(
        (schemas[part]! as Map)['additionalProperties'],
        isFalse,
        reason: '$part takes no colour of its own',
      );
    }
  });

  group('guides', () {
    // `p0` ends at 84, off the step of 8; `p1` is dragged.
    List<String> doc() => _doc([
      ({'component': 'Text', 'text': 'Under'}, _box(0, 0, 84, 40)),
      ({'component': 'Text', 'text': 'Level'}, _box(96, 48, 200, 96)),
    ]);

    testWidgets('a side that comes near a side of another part goes to it, '
        'with a guide while the drag lasts', (tester) async {
      final moves = <ViewBoxMove>[];
      await tester.pumpWidget(_app(doc(), onBox: moves.add));
      await tester.pump();
      expect(find.byKey(const ValueKey('guides-p1')), findsNothing);

      // 8 px is 10 units of the sheet: the left side comes to 86, two
      // units from the 84 where `p0` ends (the step would give 88).
      final g = await tester.startGesture(
        tester.getCenter(find.byKey(const ValueKey('drag-p1'))),
        kind: PointerDeviceKind.mouse,
      );
      await g.moveBy(const Offset(-4, 0));
      await g.moveBy(const Offset(-4, 0));
      await tester.pump();
      expect(find.byKey(const ValueKey('guides-p1')), findsOneWidget);
      await g.up();
      await tester.pump();

      final m = moves.single;
      expect((m.id, m.x, m.y, m.w, m.h), ('p1', 84, 48, 200, 96));
      expect(find.byKey(const ValueKey('guides-p1')), findsNothing);
    });

    testWidgets('far from every other part the corner goes to the step, '
        'with no guide', (tester) async {
      final moves = <ViewBoxMove>[];
      await tester.pumpWidget(_app(doc(), onBox: moves.add));
      await tester.pump();

      // 80 px is 100 units along, 40 px is 50 down: 196 and 98, to the
      // step 200 and 96.
      final g = await tester.startGesture(
        tester.getCenter(find.byKey(const ValueKey('drag-p1'))),
        kind: PointerDeviceKind.mouse,
      );
      await g.moveBy(const Offset(40, 20));
      await g.moveBy(const Offset(40, 20));
      await tester.pump();
      expect(find.byKey(const ValueKey('guides-p1')), findsNothing);
      await g.up();
      await tester.pump();

      final m = moves.single;
      expect((m.x, m.y), (200, 96));
    });

    testWidgets("the handle's side goes to a side of another part", (
      tester,
    ) async {
      final moves = <ViewBoxMove>[];
      await tester.pumpWidget(
        _app(
          _doc([
            ({'component': 'Text', 'text': 'Under'}, _box(0, 200, 404, 40)),
            ({'component': 'Text', 'text': 'Level'}, _box(96, 48, 200, 96)),
          ]),
          picked: 'p1',
          onBox: moves.add,
        ),
      );
      await tester.pump();

      // The right side is at 296; 84 px is 105 units: 401, three from
      // the 404 where `p0` ends (the step would give a width of 304).
      final g = await tester.startGesture(
        tester.getCenter(find.byKey(const ValueKey('size-p1'))),
        kind: PointerDeviceKind.mouse,
      );
      await g.moveBy(const Offset(42, 0));
      await g.moveBy(const Offset(42, 0));
      await g.up();
      await tester.pump();

      final m = moves.single;
      expect((m.x, m.y, m.w, m.h), (96, 48, 308, 96));
    });
  });
}
