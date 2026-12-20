// `Grid` of `wyrm:views` (docs/design/specs/views-builder.md): 12 columns,
// row after row, a width per density, drawn from a document.
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/charts/trend.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/catalog/part_data.dart';
import 'package:ui/views/view_grid.dart';
import 'package:ui/views/view_style.dart';
import 'package:ui/views/view_surface.dart';

import 'frames/fixed_trend_format.dart';

TrendFormat _format() => FixedTrendFormat(
  locale: 'test',
  clockOf: (t) => '12:00',
  clockSecondsOf: (t) => '12:00:00',
  dayOf: (t) => 'Thu 12 Nov',
  weekdayOf: (t) => 'Thu',
);

List<String> _doc() => [
  jsonEncode({
    'version': 'v0.9',
    'createSurface': {'surfaceId': 'g', 'catalogId': 'wyrm:views/0.1'},
  }),
  jsonEncode({
    'version': 'v0.9',
    'updateComponents': {
      'surfaceId': 'g',
      'components': [
        {
          'id': 'root',
          'component': 'Grid',
          'children': ['a', 'b', 'c'],
          'cells': [
            {'w': 8, 'h': 2, 'tablet': 12},
            {'w': 4, 'phone': 6},
            {'w': 6},
          ],
        },
        {'id': 'a', 'component': 'Text', 'text': 'A'},
        {'id': 'b', 'component': 'Text', 'text': 'B'},
        {'id': 'c', 'component': 'Text', 'text': 'C'},
      ],
    },
  }),
];

void main() {
  setUpAll(() => S.load(const Locale('en')));

  test('a row holds 12 columns; what does not fit starts the next', () {
    expect(ViewGrid.rows([8, 4, 6, 6, 12, 3]), [
      [0, 1],
      [2, 3],
      [4],
      [5],
    ]);
    expect(ViewGrid.rows([]), isEmpty);
  });

  test('a cell reads its widths; what is out of 1…12 is brought in', () {
    final c = ViewCell.of({'w': 40, 'h': 0, 'tablet': 6});
    expect((c.w, c.h, c.tablet, c.phone), (12, null, 6, null));
    expect(ViewGrid.span(c, ViewDensity.desktop), 12);
    expect(ViewGrid.span(c, ViewDensity.panel), 6);
    expect(ViewGrid.span(c, ViewDensity.phone), 12);
    expect(ViewCell.of(null).w, 12);
  });

  Future<void> pump(WidgetTester tester, ViewDensity density) async {
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1232, 800);
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        theme: darkTheme(),
        home: Scaffold(
          body: ViewSurface(
            surfaceId: 'g',
            messages: _doc(),
            data: const {},
            density: density,
            format: _format(),
            onAction: (_) {},
            padding: EdgeInsets.zero,
          ),
        ),
      ),
    );
    await tester.pump();
  }

  Size cell(WidgetTester tester, int i) =>
      tester.getSize(find.byKey(ValueKey('cell-$i')));

  testWidgets('desktop: 8 + 4 in a row, then 6; a height in rows', (
    tester,
  ) async {
    await pump(tester, ViewDensity.desktop);
    // 1232 wide, gap 12: a column is 91.67 wide.
    expect(cell(tester, 0).width, moreOrLessEquals(817.3, epsilon: .1));
    expect(cell(tester, 1).width, moreOrLessEquals(402.7, epsilon: .1));
    expect(cell(tester, 0).height, 80 * 2 + 12);
    final a = tester.getTopLeft(find.byKey(const ValueKey('cell-0')));
    final b = tester.getTopLeft(find.byKey(const ValueKey('cell-1')));
    final c = tester.getTopLeft(find.byKey(const ValueKey('cell-2')));
    expect(b.dy, a.dy);
    expect(c.dy, greaterThan(a.dy));
    expect(c.dx, a.dx);
  });

  testWidgets('a panel takes `tablet`, a phone `phone` or the row', (
    tester,
  ) async {
    await pump(tester, ViewDensity.panel);
    expect(cell(tester, 0).width, 1232);

    await pump(tester, ViewDensity.phone);
    expect(cell(tester, 0).width, 1232);
    expect(cell(tester, 1).width, moreOrLessEquals(610, epsilon: .1));
  });
}
