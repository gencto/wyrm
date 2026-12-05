// Views (docs/design/specs/views-builder.md): the list of the projects
// Studio keeps, New view, and the inspector's Publish and Remove.
import 'package:app/connectors/views_page_connector.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_status.dart';
import 'package:storage/storage.dart';
import 'package:ui/inputs/switch_row.dart';
import 'package:ui/pages/views_page.dart';
import 'package:ui/theme/common.dart';

import '../../business/test/support/fake_wyrm.dart';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<Store<AppState>> pump(WidgetTester tester) async {
    final store = fakeStore(
      settings: InMemoryKeyValueStorage(),
      clock: () => DateTime.utc(2026, 12, 5, 10),
    );
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1440, 900);
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      StoreProvider(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          home: const Scaffold(body: ViewsPageConnector()),
        ),
      ),
    );
    return store;
  }

  Future<void> create(WidgetTester tester, String name, String tags) async {
    await tester.tap(find.text('New view').first);
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const ValueKey('new-view-name')), name);
    await tester.enterText(find.byKey(const ValueKey('new-view-tags')), tags);
    await tester.pump();
    await tester.tap(find.text('Create'));
    await tester.pumpAndSettle();
  }

  /// Scrolls [what] into the screen, then taps it.
  Future<void> tapShown(WidgetTester tester, Finder what) async {
    await tester.ensureVisible(what);
    await tester.pumpAndSettle();
    await tester.tap(what);
  }

  ViewsPage page(WidgetTester tester) =>
      tester.widget<ViewsPage>(find.byType(ViewsPage));

  testWidgets('no view yet; New view makes one and picks it', (tester) async {
    final store = await pump(tester);
    expect(find.text('No views yet. New view starts one.'), findsOneWidget);

    await tester.tap(find.text('New view').first);
    await tester.pumpAndSettle();
    expect(find.text('Type a name with a letter or a digit.'), findsOneWidget);
    await tester.enterText(
      find.byKey(const ValueKey('new-view-name')),
      'Pump station',
    );
    await tester.pump();
    expect(find.text('Its id will be pump-station'), findsOneWidget);
    await tester.enterText(
      find.byKey(const ValueKey('new-view-tags')),
      'line2, water',
    );
    await tester.tap(find.text('Create'));
    await tester.pumpAndSettle();

    final p = store.state.views.projects.single;
    expect((p.id, p.title), ('pump-station', 'Pump station'));
    expect(p.tags, ['line2', 'water']);
    final vm = page(tester).vm;
    expect(vm.picked, 'pump-station');
    expect(vm.projects.single.status, ViewStatusTag.neverPublished);
    expect(find.text('line2 · water'), findsOneWidget);
    expect(find.text('never published'), findsWidgets);
  });

  testWidgets('Publish makes v1; the filter tells drafts apart', (
    tester,
  ) async {
    final store = await pump(tester);
    await create(tester, 'Pump station', '');
    await create(tester, 'Boiler room', '');
    expect(page(tester).vm.picked, 'boiler-room');

    await tester.tap(find.text('Publish'));
    await tester.pumpAndSettle();
    expect(
      store.state.views.projects
          .firstWhere((p) => p.id == 'boiler-room')
          .status,
      ViewProjectStatus.published,
    );
    expect(find.text('v1 published'), findsWidgets);

    await tester.tap(find.text('Drafts'));
    await tester.pumpAndSettle();
    expect([for (final p in page(tester).vm.projects) p.id], ['pump-station']);
    await tester.tap(find.text('Published'));
    await tester.pumpAndSettle();
    expect([for (final p in page(tester).vm.projects) p.id], ['boiler-room']);
  });

  testWidgets('Remove asks first', (tester) async {
    final store = await pump(tester);
    await create(tester, 'Pump station', '');

    await tapShown(tester, find.text('Remove…'));
    await tester.pumpAndSettle();
    expect(find.text('Remove this view?'), findsOneWidget);
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(store.state.views.projects, hasLength(1));

    await tapShown(tester, find.text('Remove…'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remove'));
    await tester.pumpAndSettle();
    expect(store.state.views.projects, isEmpty);
    expect(find.text('No views yet. New view starts one.'), findsOneWidget);
  });

  testWidgets('Details… changes the labels and lets it set values', (
    tester,
  ) async {
    final store = await pump(tester);
    await create(tester, 'Pump station', 'line2');
    expect(store.state.views.projects.single.writes, isFalse);

    await tapShown(tester, find.text('Details…'));
    await tester.pumpAndSettle();
    expect(find.text('View details'), findsOneWidget);
    expect(find.textContaining('Its id will be'), findsNothing);
    await tester.enterText(
      find.byKey(const ValueKey('new-view-description')),
      'North\nstation',
    );
    await tester.enterText(
      find.byKey(const ValueKey('new-view-access')),
      'operator, engineer',
    );
    await tapShown(tester, find.byType(AppSwitch));
    await tester.pump();
    await tapShown(tester, find.text('Save'));
    await tester.pumpAndSettle();

    final p = store.state.views.projects.single;
    expect(p.description, 'North\nstation');
    expect(p.access, ['operator', 'engineer']);
    expect(p.writes, isTrue);
    expect(p.tags, ['line2']);
  });

  testWidgets('Unpublish takes a published view back', (tester) async {
    final store = await pump(tester);
    await create(tester, 'Pump station', '');
    await tapShown(tester, find.text('Publish'));
    await tester.pumpAndSettle();

    await tapShown(tester, find.text('Unpublish'));
    await tester.pumpAndSettle();
    expect(
      store.state.views.projects.single.status,
      ViewProjectStatus.withdrawn,
    );
    expect(find.text('v1 withdrawn'), findsWidgets);
  });
}
