import 'package:app/connectors/views_lab_page_connector.dart';
import 'package:app/preview_app.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/nodes/actions/set_tree_filter_action.dart';
import 'package:business/redux/views/actions/add_view_keys_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/set_view_data_action.dart';
import 'package:business/redux/views/actions/set_view_project_action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/wyrm/views/view_now.dart';
import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_key_state.dart';
import 'package:ui/pages/views_lab_page.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/view_preview.dart';

import '../../business/test/support/fake_wyrm.dart';
import '../../business/test/support/view_samples.dart';
import 'support/rebuilds.dart';

const _cpu = 'wy/plant/downstream/s7/plc1/cpu';

/// The views lab and a preview window are built again only when something
/// they draw changed (studio-rules §9): a dispatch elsewhere and the same
/// keys again leave them as they are; a value the page reads still
/// reaches it. It prints the time of one dispatch and asserts no time.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  FakeSession session() => FakeSession(
    who: identityOf(
      subject: 'user:olena',
      site: 'plant',
      roles: const ['admin'],
      max: 'config',
      grants: const [('wy/plant/**', 'config')],
    ),
  );

  void quietOverflow() {
    // The test's font is wider than the lab's narrow left side.
    final report = FlutterError.onError;
    FlutterError.onError = (details) {
      if (!'${details.exception}'.contains('overflowed')) {
        report?.call(details);
      }
    };
    addTearDown(() => FlutterError.onError = report);
  }

  Future<Store<AppState>> lab(WidgetTester t) async {
    final s = session();
    final store = fakeStore(login: FakeLogin(session: s));
    await t.runAsync(() async {
      await depsOf(store).attach(s);
      for (final f in viewSampleFiles) {
        await rootBundle.loadString('assets/views/$f');
      }
    });
    t.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1800, 1000);
    addTearDown(t.view.reset);
    quietOverflow();
    await t.pumpWidget(
      StoreProvider(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          home: const ViewsLabPageConnector(),
        ),
      ),
    );
    for (var i = 0; i < 20 && store.isWaiting(OpenViewsLabAction); i++) {
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 10)),
      );
      await t.pump();
    }
    expect(store.state.views.open, isTrue);
    return store;
  }

  Future<void> leavesQuiet<W extends Widget>(
    WidgetTester t,
    Store<AppState> s,
    String screen,
  ) async {
    final filter = await rebuilds<W>(
      t,
      (i) => s.dispatchSync(SetTreeFilterAction('q$i')),
    );
    report('$screen, nodes.treeFilter', filter);
    expect(filter.built, 0);

    final keys = {'$_cpu/temp': const ViewKeyState.ok()};
    s.dispatchSync(AddViewKeysAction(keys));
    // The store tells a connector in a microtask: two frames hold it.
    await t.pump();
    await t.pump();
    final same = await rebuilds<W>(
      t,
      (_) => s.dispatchSync(AddViewKeysAction(keys)),
    );
    report('$screen, the same keys again', same);
    expect(same.built, 0);

    final value = await rebuilds<W>(
      t,
      (i) => s.dispatchSync(SetViewDataAction({'/$_cpu/temp': 40 + i})),
      runs: 3,
    );
    expect(value.built, 3);
  }

  testWidgets('the views lab: only what it draws builds it again', (t) async {
    final s = await lab(t);
    await leavesQuiet<ViewsLabPage>(t, s, 'Views lab');
  });

  testWidgets('a preview: only what it draws builds it again', (t) async {
    late Store<AppState> p;
    await t.runAsync(() async {
      final main = fakeStore(login: FakeLogin(session: session()));
      await depsOf(main).attach(session());
      await main.dispatchAndWait(
        OpenViewsLabAction(catalog: const {}, bundle: SampleBundle()),
      );
      main.dispatchSync(SetViewProjectAction(on: true));
      final s = session();
      p = fakeStore(login: FakeLogin(session: s));
      await depsOf(p).attach(s);
      await p.dispatchAndWait(
        ShowViewProjectAction(
          SelectViews(main.state).labProject!,
          catalog: const {},
        ),
      );
    });
    t.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1440, 900);
    addTearDown(t.view.reset);
    await t.pumpWidget(StoreProvider(store: p, child: const PreviewApp()));
    await t.pump();
    expect(viewNow(p.state.views).bindings.keys, contains('$_cpu/temp'));

    await leavesQuiet<ViewPreview>(t, p, 'Preview');
  });
}
