import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/theme/common.dart';

import '../frames/harness.dart';
import '../frames/site_switcher.dart';

/// The site switcher of the top bar with its list open: sites that answer
/// and that do not, a route under a name, names that do not fit. One
/// golden a theme at 2×, and the bar alone in a compact window.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  Future<void> shoot(
    WidgetTester tester,
    String name, {
    required String site,
    Size size = const Size(1180, 460),
    bool open = true,
    ThemeData? theme,
  }) async {
    tester.view.physicalSize = size * 2;
    tester.view.devicePixelRatio = 2;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      frame(
        switcherBar(site: site, width: size.width),
        theme: theme,
      ),
    );
    if (open) {
      await tester.tap(find.byType(PopupMenuButton<String>));
      await tester.pumpAndSettle();
    }
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  testWidgets(
    'site switcher: the list, a site that is away',
    (t) => shoot(t, 'site_switcher', site: 'plant'),
  );
  testWidgets(
    'site switcher: the list, light',
    (t) => shoot(t, 'site_switcher_light', site: 'plant', theme: lightTheme()),
  );
  testWidgets(
    'site switcher: a long name',
    (t) => shoot(
      t,
      'site_switcher_long',
      site: longSite,
      size: const Size(1180, 80),
      open: false,
    ),
  );
  testWidgets(
    'site switcher: a compact bar',
    (t) => shoot(
      t,
      'site_switcher_compact',
      site: 'cell-7',
      size: const Size(640, 80),
      open: false,
    ),
  );
}
