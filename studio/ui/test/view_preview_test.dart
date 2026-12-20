// A kept project in its own preview window (docs/studio.md §7.9): the
// project's frame and page over the whole window, nothing of the lab.
import 'dart:convert';
import 'dart:io';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/view_preview.dart';
import 'package:ui/views/view_project_shell.dart';
import 'package:ui/views/view_stage.dart';

import 'frames/fixed_trend_format.dart';

List<String> _lines(String file) {
  final dir = Directory('../docs/design/genui').existsSync()
      ? '../docs/design/genui'
      : 'docs/design/genui';
  return [
    for (final line in const LineSplitter().convert(
      File('$dir/$file').readAsStringSync(),
    ))
      if (line.trim().isNotEmpty)
        line.replaceFirst(
          RegExp(r'"version":\s*"v0\.9\.1"'),
          '"version":"v0.9"',
        ),
  ];
}

final _format = FixedTrendFormat(
  locale: 'test',
  clockOf: (t) => '12:00',
  clockSecondsOf: (t) => '12:00:00',
  dayOf: (t) => 'Thu 12 Nov',
  weekdayOf: (t) => 'Thu',
);

void main() {
  setUpAll(() => S.load(const Locale('en')));

  testWidgets('draws the project frame around the page, no lab', (
    tester,
  ) async {
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(900, 600);
    addTearDown(tester.view.reset);
    final picked = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        theme: darkTheme(),
        home: ViewPreview(
          stage: ViewStageVm(
            surfaceId: 'demo-plant',
            messages: _lines('demo-plant.a2ui.jsonl').lock,
            data: const IMapConst({}),
            format: _format,
            shell: const ViewProjectVm(
              title: 'Plant · demo',
              crumbs: ['Overview'],
              items: [
                ViewNavItemVm(
                  id: 'overview',
                  label: 'Overview',
                  selected: true,
                ),
                ViewNavItemVm(id: 'device', label: 'Device'),
              ],
            ),
          ),
          onAction: (_) {},
          onItem: picked.add,
          onCrumb: (_) {},
          onPageBack: null,
        ),
      ),
    );
    await tester.pump();

    expect(find.byType(ViewProjectShell), findsOneWidget);
    expect(find.text('Plant · demo'), findsWidgets);
    // nothing of the lab: no samples, no checks
    expect(find.text(S.current.viewsSample.toUpperCase()), findsNothing);
    expect(find.text(S.current.viewsTabChecks), findsNothing);

    await tester.tap(find.text('Device').first);
    expect(picked, ['device']);
    await tester.pumpWidget(const SizedBox());
  });

  testWidgets('says why a window has nothing to show', (tester) async {
    await tester.pumpWidget(
      MaterialApp(theme: darkTheme(), home: const PreviewGone()),
    );

    expect(find.text(S.current.previewGone), findsOneWidget);
  });
}
