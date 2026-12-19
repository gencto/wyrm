// The views lab's connector (docs/design/specs/genui-views.md §4): what it
// hands the page, read from the store through selectors and mappers.
import 'package:app/connectors/views_lab_page_connector.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/set_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_source_action.dart';
import 'package:business/wyrm/views/view_now.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_origin.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/pages/views_lab_page.dart';
import 'package:ui/theme/common.dart';

import '../../business/test/support/fake_wyrm.dart';
import '../../business/test/support/view_samples.dart';

const _d1 = 'wy/plant/downstream/bacnet/sim/d1';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<Store<AppState>> pump(WidgetTester tester) async {
    final session = FakeSession(
      who: identityOf(
        subject: 'user:olena',
        site: 'plant',
        roles: const ['admin'],
        max: 'config',
        grants: const [('wy/plant/**', 'config')],
      ),
    );
    final store = fakeStore(login: FakeLogin(session: session));
    // The page opens the lab from the app's assets: read once for real
    // here, the bundle then answers the page's reads from its cache.
    await tester.runAsync(() async {
      await depsOf(store).attach(session);
      for (final f in viewSampleFiles) {
        await rootBundle.loadString('assets/views/$f');
      }
    });
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1800, 1000);
    addTearDown(tester.view.reset);
    // The test's font is wider than the lab's narrow left side: a row that
    // overflows is drawn as it is; this test reads what the page is handed.
    final report = FlutterError.onError;
    FlutterError.onError = (details) {
      if (!'${details.exception}'.contains('overflowed')) {
        report?.call(details);
      }
    };
    addTearDown(() => FlutterError.onError = report);
    await tester.pumpWidget(
      StoreProvider(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          home: const ViewsLabPageConnector(),
        ),
      ),
    );
    for (var i = 0; i < 20 && store.isWaiting(OpenViewsLabAction); i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 10)),
      );
      await tester.pump();
    }
    expect(store.state.views.open, isTrue);
    return store;
  }

  ViewsLabPage page(WidgetTester tester) =>
      tester.widget<ViewsLabPage>(find.byType(ViewsLabPage));

  testWidgets('a sample alone: no shell, the samples by name', (tester) async {
    await pump(tester);

    final p = page(tester);
    expect(p.samples, ['demo-plant', 'pump-station']);
    expect(p.pasted, isNull);
    expect(p.sample.value, 'demo-plant');
    expect(p.stage.surfaceId, 'demo-plant');
    expect(p.stage.messages, isNotEmpty);
    expect(p.stage.shell, isNull);
    expect(p.project.enabled, isTrue);
    expect(p.onSaveProject, isNull);
  });

  testWidgets('Project on: the shell of the project, at the page shown', (
    tester,
  ) async {
    final store = await pump(tester);
    store
      ..dispatchSync(SetViewProjectAction(on: true))
      ..dispatchSync(OpenViewPageAction('device', params: {'device': _d1}));
    await tester.pump();

    final shell = page(tester).stage.shell!;
    expect(shell.title, 'Plant · demo');
    expect(shell.crumbs, ['Overview', 'BACnet devices › Device d1']);
    expect(shell.items.first.id, 'overview');
    expect(shell.items[1].id, '');
    expect(page(tester).onPageBack, isNotNull);
    expect(page(tester).onSaveProject, isNotNull);
    expect(page(tester).stage.surfaceId, 'device');
  });

  testWidgets('pasted text: its tab, and the checks of a bad manifest', (
    tester,
  ) async {
    final store = await pump(tester);
    store.dispatchSync(
      SetViewSourceAction(viewSample('demo-plant.a2ui.jsonl')),
    );
    await tester.pump();

    expect(store.state.views.sample, const ViewOrigin.pasted());
    expect(page(tester).pasted, 'pasted');
    expect(page(tester).sample.value, 'pasted');
    expect(find.text(S.current.viewsPasted), findsOneWidget);

    store
      ..dispatchSync(SetViewProjectAction(on: true))
      ..dispatchSync(SetViewSourceAction('{"wyrm_views": 2}'));
    await tester.pump();
    // the pasted text has no project: the switch does nothing
    expect(page(tester).stage.shell, isNull);
  });

  testWidgets('Show with Project on edits the page on the stage', (
    tester,
  ) async {
    final store = await pump(tester);
    store.dispatchSync(SetViewProjectAction(on: true));
    await tester.pump();
    final before = page(tester).stage.messages;

    store.dispatchSync(
      SetViewSourceAction(
        '${viewSample('demo-plant.a2ui.jsonl').trimRight()}\n'
        '{"version": "v0.9.1", "updateComponents": {"surfaceId": '
        '"demo-plant", "components": [{"id": "x", "component": "Nope"}]}}',
      ),
    );
    await tester.pump();

    final p = page(tester);
    expect(p.stage.messages.length, before.length + 1);
    expect(p.stage.shell?.title, 'Plant · demo');
    expect(p.checks.map((c) => c.tone), contains(Tone.warn));
    expect(p.problems, greaterThan(0));
  });
}
