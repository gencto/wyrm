// `Stack` and `Image` of `wyrm:views` (docs/design/specs/genui-views.md
// §3.6), and the drag of a placed part on the builder's stage
// (docs/design/specs/views-builder.md, phase 9).
import 'dart:convert';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/view_canvas.dart';
import 'package:ui/views/view_edit_scope.dart';
import 'package:ui/views/view_image.dart';
import 'package:ui/views/view_stack.dart';
import 'package:ui/views/view_style.dart';
import 'package:ui/views/view_surface.dart';

import 'frames/fixed_trend_format.dart';

List<String> _doc(Map<String, Object?> root) => [
  jsonEncode({
    'version': 'v0.9',
    'createSurface': {'surfaceId': 'm', 'catalogId': 'wyrm:views/0.1'},
  }),
  jsonEncode({
    'version': 'v0.9',
    'updateComponents': {
      'surfaceId': 'm',
      'components': [
        {'id': 'root', ...root},
        {'id': 'a', 'component': 'Text', 'text': 'Under'},
        {'id': 'b', 'component': 'Text', 'text': 'Level'},
      ],
    },
  }),
];

const Map<String, Object?> _stack = {
  'component': 'Stack',
  'ratio': 2,
  'children': ['a', 'b'],
  'boxes': [
    null,
    {'x': 10, 'y': 20, 'w': 30, 'h': 40},
  ],
};

const Map<String, Object?> _canvas = {
  'component': 'Canvas',
  'width': 1000,
  'height': 500,
  'children': ['a', 'b'],
  'boxes': [
    {'x': 0, 'y': 0, 'w': 80, 'h': 40},
    {'x': 96, 'y': 48, 'w': 200, 'h': 96},
  ],
};

Widget _app(
  Map<String, Object?> root, {
  double width = 800,
  String? picked,
  ValueChanged<String>? onPick,
  ValueChanged<ViewBoxMove>? onBox,
}) => MaterialApp(
  theme: darkTheme(),
  home: Scaffold(
    body: Align(
      alignment: .topLeft,
      child: SizedBox(
        width: width,
        child: ViewSurface(
          surfaceId: 'm',
          messages: _doc(root),
          data: const {},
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
          onPick: onPick,
          onBox: onBox,
        ),
      ),
    ),
  ),
);

Future<void> _drag(WidgetTester tester, Finder at, Offset by) async {
  final g = await tester.startGesture(
    tester.getCenter(at),
    kind: PointerDeviceKind.mouse,
  );
  await g.moveBy(by / 2);
  await g.moveBy(by / 2);
  await g.up();
  await tester.pump();
}

void main() {
  setUpAll(() => S.load(const Locale('en')));

  setUp(() {
    final view =
        TestWidgetsFlutterBinding.ensureInitialized()
            .platformDispatcher
            .views
            .first
          ..devicePixelRatio = 1
          ..physicalSize = const Size(1400, 900);
    addTearDown(view.reset);
  });

  testWidgets('a stack: boxes in percent of its area; no box fills it', (
    tester,
  ) async {
    for (final width in [800.0, 400.0]) {
      await tester.pumpWidget(_app(_stack, width: width));
      await tester.pump();
      final area = tester.getRect(find.byType(ViewStack));
      // Nothing gives it a height: its ratio does.
      expect(area.size, Size(width, width / 2));
      expect(tester.getRect(find.byKey(const ValueKey('box-0'))), area);
      expect(
        tester.getRect(find.byKey(const ValueKey('box-1'))),
        Rect.fromLTWH(
          area.left + area.width * .1,
          area.top + area.height * .2,
          area.width * .3,
          area.height * .4,
        ),
      );
    }
    expect(find.text('Under'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('outside the builder a placed part is not dragged', (
    tester,
  ) async {
    await tester.pumpWidget(_app(_stack));
    await tester.pump();
    expect(find.byKey(const ValueKey('drag-b')), findsNothing);
  });

  testWidgets('a drag in a stack tells the box in percent, snapped', (
    tester,
  ) async {
    final moves = <ViewBoxMove>[];
    final picks = <String>[];
    await tester.pumpWidget(
      _app(_stack, onPick: picks.add, onBox: moves.add),
    );
    await tester.pump();
    await _drag(
      tester,
      find.byKey(const ValueKey('drag-b')),
      const Offset(80, 44),
    );
    final m = moves.single;
    // 80 px along is 10 %; 44 px down is 11 %.
    expect((m.id, m.x, m.y, m.w, m.h), ('b', 20, 31, 30, 40));
    // The part stays where it was dropped until the document says so.
    expect(
      tester.getRect(find.byKey(const ValueKey('box-1'))).left,
      800 * .2,
    );

    // A drag that ends where it began tells nothing.
    moves.clear();
    await _drag(tester, find.byKey(const ValueKey('drag-a')), Offset.zero);
    expect(moves, isEmpty);
  });

  testWidgets("a drag on a canvas: the sheet's units, on its step; the "
      'handle of the picked part sizes it', (tester) async {
    final moves = <ViewBoxMove>[];
    // The sheet of 1000 is shown 500 wide: 50 px is 100 units.
    await tester.pumpWidget(
      _app(_canvas, width: 500, picked: 'b', onPick: (_) {}, onBox: moves.add),
    );
    await tester.pump();
    expect(find.byType(ViewCanvas), findsOneWidget);
    await _drag(
      tester,
      find.byKey(const ValueKey('drag-b')),
      const Offset(50, -100),
    );
    final m = moves.single;
    // 96 + 100 = 196 → 200 on the step of 8; above the sheet stops at 0.
    expect((m.id, m.x, m.y, m.w, m.h), ('b', 200, 0, 200, 96));

    // Only the picked part has the handle.
    expect(find.byKey(const ValueKey('size-a')), findsNothing);
    moves.clear();
    await tester.pumpWidget(
      _app(_canvas, width: 500, picked: 'b', onPick: (_) {}, onBox: moves.add),
    );
    await tester.pump();
    expect(find.byKey(const ValueKey('size-b')), findsOneWidget);
  });

  test('an address of a picture: http and https only', () {
    Uri? of(String src) => ViewImageVm(src: src).address;
    expect(of(' https://cam.plant/snap.jpg ')?.host, 'cam.plant');
    expect(of('http://10.0.0.5:8080/a.png')?.port, 8080);
    for (final src in [
      '',
      'file:///etc/passwd',
      'data:image/png;base64,AA',
      'javascript:1',
      'cam/snap.jpg',
      'https://',
    ]) {
      expect(of(src), isNull, reason: src);
    }
    expect(ViewImageFit.fromWire('cover'), ViewImageFit.cover);
    expect(ViewImageFit.fromWire('tile'), ViewImageFit.contain);
  });

  testWidgets('a picture is drawn from its source; no address: a note', (
    tester,
  ) async {
    late ui.Image picture;
    await tester.runAsync(() async {
      picture = await createTestImage(width: 4, height: 2);
    });
    final asked = <(Uri, Duration)>[];
    Widget app(ViewImageVm vm, {bool network = true}) => MaterialApp(
      theme: darkTheme(),
      home: ViewScope(
        network: network,
        density: ViewDensity.desktop,
        format: FixedTrendFormat(
          locale: 'test',
          clockOf: (t) => '',
          clockSecondsOf: (t) => '',
          dayOf: (t) => '',
          weekdayOf: (t) => '',
        ),
        child: Center(
          child: SizedBox(
            width: 200,
            height: 100,
            child: ViewImage(
              vm: vm,
              source: (address, age) {
                asked.add((address, age));
                return _Still(picture);
              },
            ),
          ),
        ),
      ),
    );

    await tester.pumpWidget(app(const ViewImageVm(src: 'not an address')));
    expect(find.text('no picture'), findsOneWidget);
    expect(asked, isEmpty);

    await tester.pumpWidget(
      app(const ViewImageVm(src: 'https://cam.plant/a.png', fit: .cover)),
    );
    await tester.pump();
    expect(find.text('no picture'), findsNothing);
    final raw = tester.widget<RawImage>(find.byType(RawImage));
    expect(raw.fit, BoxFit.cover);
    // Without `refresh` it is read once and kept a day.
    expect(asked.single.$2, ViewImage.kept);

    // A surface that may not use the network: the address, no request.
    asked.clear();
    await tester.pumpWidget(const SizedBox());
    const beacon = ViewImageVm(
      src: 'http://10.0.0.5/beacon?id=1',
      refresh: Duration(seconds: 1),
    );
    await tester.pumpWidget(app(beacon, network: false));
    await tester.pump(const Duration(seconds: 5));
    expect(asked, isEmpty);
    expect(find.text('http://10.0.0.5/beacon?id=1'), findsOneWidget);
    await tester.pumpWidget(app(beacon));
    expect(asked, hasLength(1));
    await tester.pumpWidget(app(beacon, network: false));
    await tester.pump(const Duration(seconds: 5));
    expect(asked, hasLength(1));

    // With `refresh` it is read again on its period, never faster than
    // the quickest.
    asked.clear();
    await tester.pumpWidget(
      app(
        const ViewImageVm(
          src: 'https://cam.plant/a.png',
          refresh: Duration(milliseconds: 10),
        ),
      ),
    );
    expect(asked.length, 1);
    await tester.pump(ViewImage.quickest * 2);
    expect(asked.length, 3);
    expect(find.byType(RawImage), findsOneWidget);

    await tester.pumpWidget(const SizedBox());
  });
}

/// A picture that is there at once.
class _Still extends ImageProvider<_Still> {
  _Still(this.image);

  final ui.Image image;

  @override
  Future<_Still> obtainKey(ImageConfiguration configuration) async => this;

  @override
  ImageStreamCompleter loadImage(_Still key, ImageDecoderCallback decode) =>
      OneFrameImageStreamCompleter(
        Future.value(ImageInfo(image: image.clone())),
      );
}
