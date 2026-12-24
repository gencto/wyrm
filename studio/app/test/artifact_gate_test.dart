// An HTML page of a view gets a frame of a browser only when its project
// allows it (ADR 0058, amendment 1), whichever way the project was opened:
// the viewer, *Open* in Studio, the lab, a preview window. On a computer
// the switch is not asked.
import 'dart:convert';

import 'package:app/connectors/artifact_scope_connector.dart';
import 'package:app/connectors/view_run_page_connector.dart';
import 'package:app/connectors/views_lab_page_connector.dart';
import 'package:app/preview_app.dart';
import 'package:app/viewer_main.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/view_editor/actions/import_view_page_action.dart';
import 'package:business/redux/view_editor/actions/open_view_editor_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/edit_view_project_action.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/set_view_project_meta_action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/wyrm/session.dart';
import 'package:business/wyrm/views/served_project.dart';
import 'package:business/wyrm/views/view_projects.dart';
import 'package:business/wyrm/views/viewer_host.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart' show rootBundle;
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_content.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_project_template.dart';
import 'package:storage/storage.dart';
import 'package:ui/artifacts/artifact_frame.dart';
import 'package:ui/artifacts/artifact_pane.dart';
import 'package:ui/theme/common.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../business/test/support/fake_wyrm.dart';
import '../../business/test/support/view_samples.dart';

/// A frame that runs nothing and is counted.
class _Frame implements ArtifactFrame {
  @override
  final Widget view = const SizedBox.expand();

  @override
  Future<ArtifactFrameFault?> load(String document) =>
      SynchronousFuture<ArtifactFrameFault?>(null);

  @override
  void post(String message) {}

  @override
  Stream<String> get messages => const Stream.empty();

  @override
  Future<void> get left => Future.any(const []);

  @override
  void takesPointer({required bool on}) {}

  @override
  void dispose() {}
}

/// The page's server: it sends [content] with the switch as it is.
class _Host extends ViewerHost {
  _Host(this.session, this.content, {required this.allowed})
    : super(Uri.parse('https://views.example:8480/viewer/north-plant'));

  final FakeSession session;
  final ViewProjectContent content;
  final bool allowed;

  static const _held = GatewaySession(session: 's-1', exp: 1800000000);

  @override
  Future<GatewaySession?> takeHandoff(String code) async => _held;

  @override
  Future<WyrmSession> resume(GatewaySession held) async => session;

  @override
  GatewaySession? heldBy(WyrmSession session) => _held;

  @override
  Future<String?> server() async => null;

  /// As the server writes it and the viewer reads it: a file the server
  /// would have left out is put back, so the gate alone is what is tested.
  @override
  Future<ServedView?> project(String id, {required String bearer}) async {
    final served = servedViewOf(
      servedProjectText(content, writes: false, artifacts: allowed),
    );
    return served == null
        ? null
        : ServedView(
            project: content,
            writes: served.writes,
            artifacts: served.artifacts,
          );
  }
}

enum _Way { viewer, runInStudio, lab, previewWindow }

const _id = 'north-plant';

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

  test('an HTML file is taken into a project only after the person said '
      'that they trust it', () async {
    // ADR 0058, amendment 5
    final s = session();
    final store = fakeStore(
      login: FakeLogin(session: s),
      settings: InMemoryKeyValueStorage(),
    );
    await depsOf(store).attach(s);
    await store.dispatchAndWait(
      CreateViewProjectAction(
        const ViewProjectMeta(title: 'North plant'),
        template: ViewProjectTemplate.demoPlant,
        bundle: SampleBundle(),
      ),
    );
    await store.dispatchAndWait(OpenViewEditorAction(_id));
    final before = store.state.viewEditor.docs;
    final html = utf8.encode(
      '<!doctype html><a href="https://docs.example.com/plan">plan</a>',
    );
    final asked = <(String, List<String>)>[];
    Future<void> pick({required bool yes}) => store.dispatchAndWait(
      ImportViewPageAction(
        name: 'Plan.HTML',
        size: html.length,
        read: (_, _) async => html,
        trusts: (file, found) async {
          // nothing is in place while the person is asked
          expect(store.state.viewEditor.docs, before);
          asked.add((file, found.shown.unlock));
          return yes;
        },
      ),
    );

    await pick(yes: false);
    expect(asked.single.$1, 'plan.html');
    expect(asked.single.$2, ['docs.example.com']);
    expect(store.state.viewEditor.docs, before);

    await pick(yes: true);
    expect(asked, hasLength(2));
    expect(store.state.viewEditor.docs.keys, contains('plan.html'));
  });

  /// Studio with a kept project of an HTML page, its switch at [allowed].
  Future<Store<AppState>> studio({required bool allowed}) async {
    final s = session();
    final store = fakeStore(
      login: FakeLogin(session: s),
      settings: InMemoryKeyValueStorage(),
    );
    await depsOf(store).attach(s);
    await store.dispatchAndWait(
      CreateViewProjectAction(
        const ViewProjectMeta(title: 'North plant'),
        template: ViewProjectTemplate.demoPlant,
        bundle: SampleBundle(),
      ),
    );
    await store.dispatchAndWait(OpenViewEditorAction(_id));
    final html = utf8.encode('<!doctype html><p>plan');
    await store.dispatchAndWait(
      ImportViewPageAction(
        name: 'plan.html',
        size: html.length,
        read: (_, _) async => html,
        trusts: (_, _) async => true,
      ),
    );
    // a project has it on unless its person turned it off
    expect(store.state.views.projects.single.artifactsInBrowser, isTrue);
    if (!allowed) {
      await store.dispatchAndWait(
        SetViewProjectMetaAction(
          _id,
          const ViewProjectMeta(
            title: 'North plant',
            artifactsInBrowser: false,
          ),
        ),
      );
    }
    return store;
  }

  Future<void> settle(WidgetTester tester, Store<AppState> store) async {
    for (var i = 0; i < 50; i++) {
      await tester.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 5)),
      );
      await tester.pump(const Duration(milliseconds: 20));
      if (i > 5 && !store.isWaiting(OpenViewsLabAction)) {
        return;
      }
    }
  }

  /// The frames drawn when the page is reached by [way].
  Future<int> frames(
    WidgetTester tester,
    _Way way, {
    required bool browser,
    required bool allowed,
  }) async {
    // A text kept by the bundle of the test before never arrives in this one.
    rootBundle.clear();
    var made = 0;
    debugArtifactPlatform = ArtifactPlatform(
      inBrowser: browser,
      makeFrame: () {
        made++;
        return _Frame();
      },
    );
    addTearDown(() => debugArtifactPlatform = null);
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1600, 1000);
    addTearDown(tester.view.reset);

    late Store<AppState> store;
    late Widget page;
    Widget app(Widget home) => MaterialApp(theme: darkTheme(), home: home);
    await tester.runAsync(() async {
      store = await studio(allowed: allowed);
      final content = contentOf((await depsOf(store).viewProjects.read(_id))!);
      switch (way) {
        case .runInStudio:
          await store.dispatchAndWait(
            ShowViewProjectAction(content, catalog: const {}, inStudio: true),
          );
          page = app(const ViewRunPageConnector());
        case .lab:
          await store.dispatchAndWait(EditViewProjectAction(_id));
          page = app(const ViewsLabPageConnector());
        case .previewWindow:
          // an engine of its own, which keeps no projects
          final s = session();
          store = fakeStore(login: FakeLogin(session: s));
          await depsOf(store).attach(s);
          await store.dispatchAndWait(
            ShowViewProjectAction(content, catalog: const {}),
          );
          page = const PreviewApp();
        case .viewer:
          final s = session();
          final login = FakeLogin(session: s);
          store = fakeStore(login: login);
          page = ViewerApp(
            store: store,
            host: _Host(s, content, allowed: allowed),
            landing: const ViewerLanding(project: _id, handoff: 'c'),
            login: login,
          );
      }
    });
    await tester.pumpWidget(
      StoreProvider(
        store: store,
        child: ArtifactScopeConnector(
          bridge: depsOf(store).artifactBridge,
          child: page,
        ),
      ),
    );
    await settle(tester, store);
    store.dispatchSync(OpenViewPageAction('plan'));
    await settle(tester, store);
    expect(find.byType(ArtifactPane), findsOneWidget, reason: '$way');
    expect(
      find.text(S.current.artifactStudioOnly),
      made == 0 ? findsOneWidget : findsNothing,
      reason: '$way',
    );
    await tester.pumpWidget(const SizedBox());
    return made;
  }

  for (final way in _Way.values) {
    testWidgets('${way.name}: in a browser only with the switch', (t) async {
      expect(await frames(t, way, browser: true, allowed: false), 0);
    });
    // Studio tells a preview window no switch, so such a window stays shut.
    final opened = way == .previewWindow ? 0 : 1;
    testWidgets('${way.name}: in a browser with the switch', (t) async {
      expect(await frames(t, way, browser: true, allowed: true), opened);
    });
    testWidgets('${way.name}: on a computer, either way', (t) async {
      expect(await frames(t, way, browser: false, allowed: false), 1);
      expect(await frames(t, way, browser: false, allowed: true), 1);
    });
  }
}
