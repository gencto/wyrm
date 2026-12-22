import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';

import '../frames/explorer.dart';
import '../frames/harness.dart';

/// Board *Studio · Explorer* at the canvas's 1440 × 1000, one golden per
/// frame of docs/design/specs/explorer.md §9.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }

  // The account menu's words.
  setUpAll(() => S.load(const Locale('en')));

  Future<void> shoot(
    WidgetTester tester,
    String name,
    Widget page, {
    Size size = const Size(1440, 1000),
    String? tap,
  }) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(page));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    if (tap != null) {
      await tester.tap(find.text(tap));
      await tester.pump();
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 50)),
      );
      await tester.pump(const Duration(milliseconds: 300));
    }
    await expectLater(find.byType(MaterialApp), matchesGoldenFile('$name.png'));
  }

  testWidgets('point', (t) => shoot(t, 'explorer_point', explorerPoint()));
  testWidgets(
    'the point value in the viewer',
    (t) => shoot(t, 'explorer_viewer', explorerViewer()),
  );
  testWidgets(
    'the account menu: user, language, theme, log out',
    (t) => shoot(t, 'explorer_account_menu', explorerPoint(), tap: 'OL'),
  );
  testWidgets(
    'no title bar on macOS: room for the native buttons',
    (t) => shoot(t, 'explorer_window_macos', explorerWindowMacos()),
  );
  testWidgets(
    'no title bar on Windows and Linux: the window buttons',
    (t) => shoot(t, 'explorer_window_controls', explorerWindowControls()),
  );
  testWidgets(
    'the window buttons of a maximized window, at the smallest window',
    (t) => shoot(
      t,
      'explorer_window_maximized',
      explorerWindowControls(maximized: true),
      size: const Size(1180, 680),
    ),
  );
  testWidgets('device', (t) => shoot(t, 'explorer_device', explorerDevice()));
  testWidgets(
    'the answer of an action, with Save as…',
    (t) => shoot(t, 'explorer_result', explorerResult()),
  );
  testWidgets(
    "the answer of a point's action, over the device's own actions",
    (t) => shoot(t, 'explorer_point_result', explorerPointResult()),
  );
  testWidgets('review', (t) => shoot(t, 'explorer_review', explorerReview()));
  testWidgets(
    'review: the applied actions that answered, with Show',
    (t) => shoot(t, 'explorer_review_answered', explorerReviewAnswered()),
  );
  testWidgets(
    'review: an action that answered it did not succeed',
    (t) => shoot(t, 'explorer_review_declined', explorerReviewDeclined()),
  );
  testWidgets('empty', (t) => shoot(t, 'explorer_empty', explorerEmpty()));
  testWidgets(
    'offline',
    (t) => shoot(t, 'explorer_offline', explorerOffline()),
  );
  testWidgets(
    'resized panels',
    (t) => shoot(t, 'explorer_resized', explorerResized()),
  );
  testWidgets(
    'offline: the site does not answer',
    (t) => shoot(t, 'offline_explorer_away', explorerStale()),
  );
  testWidgets(
    'offline: answers from the cache',
    (t) => shoot(
      t,
      'offline_explorer_cached',
      explorerStale(
        banner: 'Shown: the answers of plant kept 2 h ago. Reading them again…',
      ),
    ),
  );
  testWidgets('flow', (t) => shoot(t, 'explorer_flow', explorerFlow()));
  testWidgets(
    'folder',
    (t) => shoot(t, 'explorer_folder', explorerFolder()),
  );
  testWidgets(
    'the trend icons of the recorded points',
    (t) => shoot(t, 'explorer_points_recorded', explorerPointsRecorded()),
  );
  testWidgets(
    'the trend icons of the recorded points at 1024',
    (t) => shoot(
      t,
      'explorer_points_recorded_1024',
      explorerPointsRecorded(),
      size: const Size(1024, 800),
    ),
  );
  testWidgets(
    'history: the recorded points',
    (t) => shoot(t, 'explorer_history_list', explorerHistoryList()),
  );
  testWidgets(
    'history: the recorded points at 1024',
    (t) => shoot(
      t,
      'explorer_history_list_1024',
      explorerHistoryList(),
      size: const Size(1024, 800),
    ),
  );
  testWidgets(
    'history: a point picked',
    (t) => shoot(t, 'explorer_history_point', explorerHistoryPoint()),
  );
  testWidgets(
    'history: a point picked at 1024',
    (t) => shoot(
      t,
      'explorer_history_point_1024',
      explorerHistoryPoint(),
      size: const Size(1024, 800),
    ),
  );
  testWidgets(
    'history: no value recorded',
    (t) => shoot(t, 'explorer_history_empty', explorerHistoryEmpty()),
  );
  testWidgets(
    'history: no value recorded at 1024',
    (t) => shoot(
      t,
      'explorer_history_empty_1024',
      explorerHistoryEmpty(),
      size: const Size(1024, 800),
    ),
  );
  testWidgets(
    'long name',
    (t) => shoot(
      t,
      'explorer_long_name',
      explorerLongName(),
      size: const Size(1100, 800),
    ),
  );
}
