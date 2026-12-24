// Views (docs/design/specs/views-builder.md): the list of the projects
// Studio keeps, New view, and the inspector's Publish and Remove.
import 'package:app/connectors/views_page_connector.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/show_view_share_action.dart';
import 'package:business/redux/views/actions/show_viewer_record_action.dart';
import 'package:business/wyrm/views/view_projects.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_status.dart';
import 'package:models/view_share_fault.dart';
import 'package:models/viewer_record.dart';
import 'package:models/viewer_record_problem.dart';
import 'package:storage/storage.dart';
import 'package:ui/inputs/switch_row.dart';
import 'package:ui/pages/views_page.dart';
import 'package:ui/theme/common.dart';

import '../../business/test/support/fake_wyrm.dart';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<Store<AppState>> pump(
    WidgetTester tester, {
    AppState? initial,
    BaseKeyValueStorage? settings,
    double height = 900,
  }) async {
    final store = fakeStore(
      initial: initial,
      settings: settings ?? InMemoryKeyValueStorage(),
      clock: () => DateTime.utc(2026, 12, 5, 10),
    );
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = Size(1440, height);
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
    // a new project lets a browser draw its HTML pages (ADR 0058, the
    // owner's ruling of 2026-12-24)
    expect(store.state.views.projects.single.artifactsInBrowser, isTrue);

    await tapShown(tester, find.text('Details…'));
    await tester.pumpAndSettle();
    expect(find.text('View details'), findsOneWidget);
    expect(find.textContaining('Its id will be'), findsNothing);
    await tester.enterText(
      find.byKey(const ValueKey('new-view-description')),
      'North\nstation',
    );
    await tester.enterText(
      find.byKey(const ValueKey('new-view-groups')),
      'OT-Engineers, Operators',
    );
    // the second one lets a browser draw its HTML pages: a person can
    // turn that off
    expect(find.byType(AppSwitch), findsNWidgets(2));
    await tapShown(tester, find.byType(AppSwitch).first);
    await tester.pump();
    await tapShown(tester, find.byType(AppSwitch).last);
    await tester.pump();
    await tapShown(tester, find.text('Save'));
    await tester.pumpAndSettle();

    final p = store.state.views.projects.single;
    expect(p.artifactsInBrowser, isFalse);
    expect(p.description, 'North\nstation');
    expect(p.groups, ['OT-Engineers', 'Operators']);
    expect(p.writes, isTrue);
    expect(p.tags, ['line2']);
  });

  testWidgets('a view kept with roles opens for admins until Details… '
      'names groups; the known groups are offered', (tester) async {
    final settings = InMemoryKeyValueStorage();
    await settings.put(
      ViewProjects.listKey,
      '[{"id":"pumps","title":"Pumps","created":5,"access":["operator"]},'
      '{"id":"tanks","title":"Tanks","created":6,"groups":["Operators"]}]',
    );
    final kept = projectEntriesOf(await ViewProjects(settings).list());
    final store = await pump(
      tester,
      settings: settings,
      // the inspector whole: its facts stay built under its actions
      height: 1800,
      initial: AppState.initial().copyWith
          .views(projects: kept, selectedProject: 'pumps')
          .copyWith
          .site(groups: ['OT-Engineers'].lock),
    );
    await tester.pumpAndSettle();
    expect(
      find.text(
        'admins only (it named the roles operator; pick groups in Details…)',
      ),
      findsOneWidget,
    );

    await tapShown(tester, find.text('Details…'));
    await tester.pumpAndSettle();
    expect(
      find.byKey(const ValueKey('new-view-legacy-roles')),
      findsOneWidget,
    );
    expect(
      find.textContaining('This view was limited to the roles operator'),
      findsOneWidget,
    );
    // the account's own groups and those other views name
    expect(
      find.byKey(const ValueKey('new-view-group-Operators')),
      findsOneWidget,
    );
    await tapShown(
      tester,
      find.byKey(const ValueKey('new-view-group-OT-Engineers')),
    );
    await tester.pump();
    await tapShown(
      tester,
      find.byKey(const ValueKey('new-view-group-OT-Engineers')),
    );
    await tester.pump();
    expect(
      tester
          .widget<TextField>(find.byKey(const ValueKey('new-view-groups')))
          .controller
          ?.text,
      'OT-Engineers',
    );
    await tapShown(tester, find.text('Save'));
    await tester.pumpAndSettle();

    final p = store.state.views.projects.firstWhere((p) => p.id == 'pumps');
    expect(p.groups, ['OT-Engineers']);
    expect(p.legacyRoles, isEmpty);
    expect(find.text('OT-Engineers'), findsOneWidget);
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

  testWidgets('Share views switches the setting; Copy link needs a view '
      'that is published and served', (tester) async {
    final clipboard = FakeClipboard();
    final browser = FakeWebBrowser();
    final store = fakeStore(
      settings: InMemoryKeyValueStorage(),
      clock: () => DateTime.utc(2026, 12, 5, 10),
      clipboard: clipboard,
      webBrowser: browser,
    );
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1440, 1800);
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
    await create(tester, 'Boiler room', '');

    await tapShown(tester, find.text('Share views'));
    await tester.pumpAndSettle();
    expect(store.state.views.share.on, isTrue);
    expect(find.text('Stop sharing views'), findsOneWidget);
    // Nobody is logged in to a gateway in this test: it waits.
    expect(page(tester).vm.share.address, isNull);
    expect(page(tester).vm.projects.single.link, isNull);

    // The server listens, the view is a draft: still no link.
    store.dispatchSync(ShowViewShareAction(port: 8480));
    await tester.pumpAndSettle();
    expect(page(tester).vm.share.address, 'http://127.0.0.1:8480');
    expect(page(tester).vm.projects.single.link, isNull);
    await tapShown(tester, find.text('Copy link'));
    await tester.pumpAndSettle();
    expect(clipboard.text, isNull);

    // Open in browser waits for the same thing.
    expect(find.text('Open in browser'), findsOneWidget);
    await tapShown(tester, find.text('Open in browser'));
    await tester.pumpAndSettle();
    expect(browser.opened, isEmpty);

    await tapShown(tester, find.text('Publish'));
    await tester.pumpAndSettle();
    const link = 'http://127.0.0.1:8480/viewer/boiler-room';
    expect(page(tester).vm.projects.single.link, link);
    expect(find.text(link), findsOneWidget);
    await tapShown(tester, find.text('Copy link'));
    await tester.pumpAndSettle();
    expect(clipboard.text, link);
    // Published, but no server runs in this test and nobody is logged
    // in: nothing to hand over, no browser.
    await tapShown(tester, find.text('Open in browser'));
    await tester.pumpAndSettle();
    expect(browser.opened, isEmpty);

    // Open to the network: the link is the computer's HTTPS address and
    // the row names the certificate's fingerprint.
    expect(
      find.textContaining('only a browser on this computer'),
      findsOneWidget,
    );
    await tapShown(tester, find.text('Open to the network'));
    await tester.pumpAndSettle();
    expect(store.state.views.share.network, isTrue);
    expect(find.text('This computer only'), findsOneWidget);
    store.dispatchSync(
      ShowViewShareAction(port: 8480, host: '10.0.0.7', fingerprint: 'AB:CD'),
    );
    await tester.pumpAndSettle();
    expect(
      page(tester).vm.projects.single.link,
      'https://10.0.0.7:8480/viewer/boiler-room',
    );
    expect(find.textContaining('AB:CD'), findsOneWidget);

    // A fault is said in the row, and the link goes.
    store.dispatchSync(ShowViewShareAction(fault: ViewShareFault.portBusy));
    await tester.pumpAndSettle();
    expect(page(tester).vm.projects.single.link, isNull);
    expect(
      find.textContaining('another program uses the port 8480'),
      findsOneWidget,
    );

    // Another port: a number a program may use, or no Change.
    await tapShown(tester, find.text('Change the port…'));
    await tester.pumpAndSettle();
    final field = find.byKey(const ValueKey('name-dialog-field'));
    expect(find.descendant(of: field, matching: find.text('8480')), findsOne);
    for (final refused in ['80', '65536', 'x']) {
      await tester.enterText(field, refused);
      await tester.pumpAndSettle();
      await tester.tap(find.text('Change'));
      await tester.pumpAndSettle();
      expect(field, findsOneWidget, reason: refused);
    }
    await tester.enterText(field, '9090');
    await tester.pumpAndSettle();
    await tester.tap(find.text('Change'));
    await tester.pumpAndSettle();
    expect(field, findsNothing);
    expect(store.state.views.share.portSetting, 9090);
    expect(find.text('Shared views use the port 9090.'), findsOneWidget);

    // A certificate of the site's CA (ADR 0078): no fingerprint to compare.
    expect(find.text('Viewer server…'), findsNothing);
    store
      ..dispatchSync(
        ShowViewShareAction(port: 9090, host: 'desk.example', certified: true),
      )
      ..dispatchSync(
        ShowViewerRecordAction(offered: true, proposed: ['10.0.0.7'].lock),
      );
    await tester.pumpAndSettle();
    expect(find.textContaining('a certificate of the site.'), findsWidgets);

    // Nobody is an administrator here: the dialog says who can register.
    await tapShown(tester, find.text('Viewer server…'));
    await tester.pumpAndSettle();
    expect(find.textContaining('An administrator of'), findsOneWidget);
    expect(find.text('Register'), findsNothing);
    store.dispatchSync(
      ShowViewerRecordAction(
        offered: true,
        proposed: const IListConst([]),
        record: ViewerRecord(
          id: 'aa',
          name: 'desk',
          names: ['desk.example'].lock,
          port: 8480,
          notAfter: 1800000000,
          caFingerprint: 'AA:BB',
          problem: ViewerRecordProblem.port,
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.text('AA:BB'), findsOneWidget);
    expect(
      find.textContaining('use the port 9090, the record names 8480'),
      findsOneWidget,
    );
    expect(find.text('Save the CA certificate…'), findsOneWidget);
    expect(find.text('Disable'), findsNothing);
    Navigator.of(tester.element(find.text('AA:BB'))).pop();
    await tester.pumpAndSettle();
    expect(find.textContaining('needs attention'), findsOneWidget);

    await tapShown(tester, find.text('Stop sharing views'));
    await tester.pumpAndSettle();
    expect(store.state.views.share.on, isFalse);
  });
}
