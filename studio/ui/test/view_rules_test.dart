// Rules of a view's parts (docs/design/specs/genui-views.md §3.4): a part
// with `showWhen` is there only while its condition holds, and `rules`
// give a part its state, the first that holds.
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/theme/extensions/colors.dart';
import 'package:ui/views/catalog/bind.dart';
import 'package:ui/views/view_edit_scope.dart';
import 'package:ui/views/view_lamp.dart';
import 'package:ui/views/view_style.dart';
import 'package:ui/views/view_surface.dart';
import 'package:ui/views/view_value.dart';

import 'frames/fixed_trend_format.dart';

const _k = 'wy/plant/downstream/s7/plc1';

List<String> _doc(List<Map<String, Object?>> parts) => [
  jsonEncode({
    'version': 'v0.9',
    'createSurface': {'surfaceId': 'p', 'catalogId': 'wyrm:views/0.1'},
  }),
  jsonEncode({
    'version': 'v0.9',
    'updateComponents': {
      'surfaceId': 'p',
      'components': [
        {
          'id': 'root',
          'component': 'Column',
          'children': [for (final p in parts) p['id']],
        },
        ...parts,
      ],
    },
  }),
];

final ThemeData _dark = darkTheme();

Widget _app(
  List<String> messages,
  Map<String, Object?> data, {
  bool editing = false,
}) {
  final Widget surface = ViewSurface(
    surfaceId: 'p',
    messages: messages,
    data: data,
    density: ViewDensity.desktop,
    format: FixedTrendFormat(
      locale: 'test',
      clockOf: (t) => '12:00',
      clockSecondsOf: (t) => '12:00:00',
      dayOf: (t) => 'Thu 12 Nov',
      weekdayOf: (t) => 'Thu',
    ),
    onAction: (_) {},
    confirm: (_, _) async => true,
  );
  return MaterialApp(
    theme: _dark,
    home: Scaffold(
      body: editing
          ? ViewEditScope(
              picker: ViewPicker((_) {}),
              picked: null,
              child: surface,
            )
          : surface,
    ),
  );
}

ViewCondition _when(Object? json) => ViewCondition.of(json)!;

void main() {
  test('a condition: one comparison, numbers as numbers', () {
    final above = _when({'path': '/a', 'above': 80});
    expect(conditionHolds(above, const DatumNumber(80.5)), isTrue);
    expect(conditionHolds(above, const DatumNumber(80)), isFalse);
    expect(conditionHolds(above, const DatumNone()), isFalse);
    expect(conditionHolds(above, const DatumText('hot')), isFalse);
    final below = _when({'path': '/a', 'below': 5});
    expect(conditionHolds(below, const DatumNumber(4)), isTrue);
    expect(conditionHolds(below, const DatumFlag(false)), isTrue);

    // A bool point against 1, and a number against true.
    final on = _when({'path': '/a', 'equals': true});
    expect(conditionHolds(on, const DatumFlag(true)), isTrue);
    expect(conditionHolds(on, const DatumNumber(1)), isTrue);
    expect(conditionHolds(on, const DatumNumber(0)), isFalse);
    expect(conditionHolds(on, const DatumNone()), isFalse);
    final mode = _when({'path': '/a', 'equals': 'auto'});
    expect(conditionHolds(mode, const DatumText('auto')), isTrue);
    expect(conditionHolds(mode, const DatumText('hand')), isFalse);

    final not = _when({'path': '/a', 'not': 0});
    expect(conditionHolds(not, const DatumNumber(3)), isTrue);
    expect(conditionHolds(not, const DatumNumber(0)), isFalse);
    // Nothing read is "not 0" too: the part shows that it has no value.
    expect(conditionHolds(not, const DatumNone()), isTrue);

    // No path, no comparison: no condition.
    expect(ViewCondition.of({'path': '', 'equals': 1}), isNull);
    expect(ViewCondition.of({'path': '/a'}), isNull);
    expect(ViewCondition.of('x'), isNull);
  });

  testWidgets('showWhen: the part is there only while it holds', (
    tester,
  ) async {
    final doc = _doc([
      {'id': 'always', 'component': 'Text', 'text': 'Always'},
      {
        'id': 'fault',
        'component': 'Text',
        'text': 'Pump fault',
        'showWhen': {'path': '/$_k/fault', 'equals': true},
      },
    ]);
    await tester.pumpWidget(_app(doc, {'/$_k/fault': false}));
    await tester.pump();
    expect(find.text('Always'), findsOneWidget);
    expect(find.text('Pump fault'), findsNothing);

    await tester.pumpWidget(_app(doc, {'/$_k/fault': true}));
    await tester.pump();
    expect(find.text('Pump fault'), findsOneWidget);

    // No value yet: not shown.
    await tester.pumpWidget(_app(doc, const {}));
    await tester.pump();
    expect(find.text('Pump fault'), findsNothing);
  });

  testWidgets('in the builder a part with showWhen is always there', (
    tester,
  ) async {
    final doc = _doc([
      {
        'id': 'fault',
        'component': 'Text',
        'text': 'Pump fault',
        'showWhen': {'path': '/$_k/fault', 'equals': true},
      },
    ]);
    await tester.pumpWidget(_app(doc, const {}, editing: true));
    await tester.pump();
    expect(find.text('Pump fault'), findsOneWidget);
  });

  testWidgets('rules: the first that holds gives the state', (tester) async {
    final doc = _doc([
      {
        'id': 'temp',
        'component': 'Value',
        'label': 'Temp',
        'value': {'path': '/$_k/temp'},
        'warnAbove': 50,
        'rules': [
          {
            'when': {'path': '/$_k/fault', 'equals': true},
            'state': 'alarm',
          },
          {
            'when': {'path': '/$_k/temp', 'above': 30},
            'state': 'on',
          },
          // Not a rule: a state that is none. It is passed over.
          {
            'when': {'path': '/$_k/temp', 'above': 0},
            'state': 'purple',
          },
        ],
      },
      {
        'id': 'door',
        'component': 'Lamp',
        'label': 'Door',
        'on': {'path': '/$_k/door'},
        'rules': [
          {
            'when': {'path': '/$_k/door', 'equals': true},
            'state': 'warn',
          },
        ],
      },
      {
        'id': 'word',
        'component': 'Text',
        'text': 'State',
        'rules': [
          {
            'when': {'path': '/$_k/fault', 'equals': true},
            'state': 'alarm',
          },
        ],
      },
    ]);
    ViewState value() =>
        tester.widget<ViewValue>(find.byType(ViewValue)).vm.state;
    ViewState lamp() => tester.widget<ViewLamp>(find.byType(ViewLamp)).vm.state;
    Color? word() => tester.widget<Text>(find.text('State')).style?.color;
    final c = _dark.extension<AppColors>()!;

    // The value's second rule holds, before its own `warnAbove`; no rule
    // of the lamp or of the words does: their own state.
    await tester.pumpWidget(
      _app(doc, {'/$_k/temp': 60.0, '/$_k/fault': false, '/$_k/door': false}),
    );
    await tester.pump();
    expect(value(), ViewState.on, reason: 'the second rule, before warnAbove');
    expect(lamp(), ViewState.normal);
    expect(word(), c.text2);

    await tester.pumpWidget(
      _app(doc, {'/$_k/temp': 20.0, '/$_k/fault': false, '/$_k/door': true}),
    );
    await tester.pump();
    expect(value(), ViewState.normal, reason: 'no rule: its own state');
    expect(lamp(), ViewState.warn);

    await tester.pumpWidget(
      _app(doc, {'/$_k/temp': 60.0, '/$_k/fault': true, '/$_k/door': true}),
    );
    await tester.pump();
    expect(value(), ViewState.alarm, reason: 'the first rule wins');
    expect(word(), c.bad);
  });
}
