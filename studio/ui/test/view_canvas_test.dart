// `Canvas` of `wyrm:views` (docs/design/specs/views-builder.md, phase 9):
// a sheet of a fixed size, its children where their boxes say, scaled to
// the width it is shown at, drawn from a document.
import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/catalog/part_data.dart';
import 'package:ui/views/view_canvas.dart';
import 'package:ui/views/view_style.dart';
import 'package:ui/views/view_surface.dart';

import 'frames/fixed_trend_format.dart';

List<String> _doc() => [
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
          'children': ['a', 'b', 'c'],
          'boxes': [
            {'x': 100, 'y': 50, 'w': 200, 'h': 100},
            {'x': 150, 'y': 80, 'w': 300, 'h': 40},
          ],
        },
        {'id': 'a', 'component': 'Text', 'text': 'Tank'},
        {'id': 'b', 'component': 'Text', 'text': 'Level'},
        {'id': 'c', 'component': 'Text', 'text': 'No box'},
      ],
    },
  }),
];

Widget _app(double width) => MaterialApp(
  theme: darkTheme(),
  home: Scaffold(
    body: Align(
      alignment: .topLeft,
      child: SizedBox(
        width: width,
        child: ViewSurface(
          surfaceId: 'm',
          messages: _doc(),
          data: const {},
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
        ),
      ),
    ),
  ),
);

void main() {
  test('a box: numbers, and zero for what is none', () {
    final b = ViewBox.of({'x': 10, 'y': 2.5, 'w': -3, 'h': 'tall'});
    expect((b.x, b.y, b.w, b.h), (10, 2.5, 0, 0));
    final none = ViewBox.of(null);
    expect((none.x, none.w), (0, 0));
  });

  testWidgets('children sit in their boxes, scaled with the sheet', (
    tester,
  ) async {
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1400, 900);
    addTearDown(tester.view.reset);

    for (final width in [1000.0, 500.0]) {
      await tester.pumpWidget(_app(width));
      await tester.pump();
      final sheet = tester.getRect(find.byType(ViewCanvas));
      final scale = sheet.width / 1000;
      // The sheet keeps its proportions at any width.
      expect(sheet.height / sheet.width, closeTo(0.5, 0.001));
      Rect on(String key) {
        final r = tester.getRect(find.byKey(ValueKey(key)));
        return Rect.fromLTWH(
          (r.left - sheet.left) / scale,
          (r.top - sheet.top) / scale,
          r.width / scale,
          r.height / scale,
        );
      }

      Matcher near(Rect r) => within<Rect>(
        distance: 0.5,
        from: r,
        distanceFunction: (a, b) => [
          (a.left - b.left).abs(),
          (a.top - b.top).abs(),
          (a.width - b.width).abs(),
          (a.height - b.height).abs(),
        ].reduce((x, y) => x > y ? x : y),
      );
      expect(on('box-0'), near(const Rect.fromLTWH(100, 50, 200, 100)));
      expect(on('box-1'), near(const Rect.fromLTWH(150, 80, 300, 40)));
    }

    // A child without a box is not drawn; the others are.
    expect(find.text('Tank'), findsOneWidget);
    expect(find.text('No box'), findsNothing);
    expect(tester.takeException(), isNull);
  });
}
