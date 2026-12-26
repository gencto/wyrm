// The view projects Studio keeps on this computer and the preview window's
// handoff (docs/studio.md §7.9): *Save to Studio* in the lab, the list the
// tray names, and what one engine hands the other.
import 'package:async_redux/async_redux.dart';
import 'package:business/persistor.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/close_view_run_action.dart';
import 'package:business/redux/views/actions/close_views_lab_action.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/edit_view_project_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/pick_view_sample_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/redux/views/actions/remove_view_project_action.dart';
import 'package:business/redux/views/actions/run_view_action.dart';
import 'package:business/redux/views/actions/save_view_project_action.dart';
import 'package:business/redux/views/actions/set_selected_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_project_meta_action.dart';
import 'package:business/redux/views/actions/set_view_projects_filter_action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/redux/views/actions/unpublish_view_project_action.dart';
import 'package:business/wyrm/access_token.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:business/wyrm/decode/preview_handoff.dart';
import 'package:business/wyrm/decode/view_doc.dart';
import 'package:business/wyrm/decode/view_project.dart';
import 'package:business/wyrm/failures.dart';
import 'package:business/wyrm/session.dart';
import 'package:business/wyrm/views/view_now.dart';
import 'package:business/wyrm/views/view_projects.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show ThemeMode;
import 'package:models/ca_pin.dart';
import 'package:models/grant.dart';
import 'package:models/view_origin.dart';
import 'package:models/view_project_content.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_project_status.dart';
import 'package:models/view_project_template.dart';
import 'package:models/view_sample.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart' hide Grant;

import 'support/fake_wyrm.dart';
import 'support/view_samples.dart';

void main() {
  late InMemoryKeyValueStorage settings;
  var now = DateTime.utc(2026, 12, 2, 10);

  Future<Store<AppState>> lab() async {
    final session = FakeSession(
      api: FakeWyrmApi(),
      who: identityOf(
        subject: 'user:admin',
        site: 'plant',
        roles: const ['admin'],
        max: 'config',
        grants: const [('wy/plant/**', 'config')],
      ),
    );
    final store = fakeStore(
      login: FakeLogin(session: session),
      settings: settings,
      clock: () => now,
    );
    await depsOf(store).attach(session);
    await store.dispatchAndWait(
      OpenViewsLabAction(catalog: const {}, bundle: SampleBundle()),
    );
    return store;
  }

  setUp(() {
    settings = InMemoryKeyValueStorage();
    now = DateTime.utc(2026, 12, 2, 10);
  });

  group('a project kept: publish, labels, remove', () {
    Future<Store<AppState>> kept() async {
      final store = await lab();
      store.dispatchSync(SetViewProjectAction(on: true));
      await store.dispatchAndWait(SaveViewProjectAction());
      return store;
    }

    test('the list names its pages and who saved it', () async {
      final p = (await kept()).state.views.projects.single;
      expect(p.pages, isNotEmpty);
      expect(p.status, ViewProjectStatus.neverPublished);
      expect(p.changed, now);
    });

    test('publish makes version 1, the next one version 2', () async {
      final store = await kept();
      await store.dispatchAndWait(PublishViewProjectAction('demo-plant'));
      var p = store.state.views.projects.single;
      expect(p.status, ViewProjectStatus.published);
      expect(p.published?.number, 1);
      expect(p.published?.published, now);

      await store.dispatchAndWait(PublishViewProjectAction('demo-plant'));
      p = store.state.views.projects.single;
      expect([for (final v in p.versions) v.number], [1, 2]);
      expect(
        (await ViewProjects(settings).readVersion('demo-plant', 2))?.manifest,
        'demo-plant.project.json',
      );
    });

    test('labels are trimmed and none is kept twice', () async {
      final store = await kept();
      await store.dispatchAndWait(
        SetViewProjectMetaAction(
          'demo-plant',
          ViewProjectMeta(
            title: ' Pump station ',
            tags: [' line2', 'line2', '', 'water'].lock,
            groups: [' OT-Engineers', 'OT-Engineers', ''].lock,
          ),
        ),
      );
      final p = store.state.views.projects.single;
      expect(p.title, 'Pump station');
      expect(p.tags, ['line2', 'water']);
      expect(p.groups, ['OT-Engineers']);
    });

    test('unpublish takes it back; publish gives it again', () async {
      final store = await kept();
      await store.dispatchAndWait(PublishViewProjectAction('demo-plant'));
      await store.dispatchAndWait(UnpublishViewProjectAction('demo-plant'));
      var p = store.state.views.projects.single;
      expect(p.status, ViewProjectStatus.withdrawn);
      expect(p.versions, hasLength(1));
      expect(
        [for (final e in SelectViews(store.state).listedProjects) e.id],
        ['demo-plant'],
      );

      await store.dispatchAndWait(PublishViewProjectAction('demo-plant'));
      p = store.state.views.projects.single;
      expect(p.status, ViewProjectStatus.published);
      expect(p.published?.number, 2);
    });

    test('a project that only shows sets nothing in its preview', () async {
      final store = await kept();
      final content = SelectViews(store.state).labProject!;
      await store.dispatchAndWait(
        ShowViewProjectAction(content, catalog: const {}),
      );
      expect(store.state.views.readOnly, isTrue);
      final status = await store.dispatchAndWait(
        RunViewAction('wyrm.set', const {'key': 'wy/plant/x', 'value': 1}),
      );
      expect(status.originalError, isA<StudioException>());

      await store.dispatchAndWait(
        ShowViewProjectAction(content, catalog: const {}, writes: true),
      );
      expect(store.state.views.readOnly, isFalse);
    });

    test('a removed project is gone from the list and the store', () async {
      final store = await kept();
      await store.dispatchAndWait(PublishViewProjectAction('demo-plant'));
      await store.dispatchAndWait(RemoveViewProjectAction('demo-plant'));
      expect(store.state.views.projects, isEmpty);
      expect(await ViewProjects(settings).read('demo-plant'), isNull);
    });
  });

  group('new view, the list, edit', () {
    Future<Store<AppState>> made(
      String name, {
      ViewProjectTemplate t = .empty,
    }) async {
      final store = await lab();
      await store.dispatchAndWait(
        CreateViewProjectAction(
          ViewProjectMeta(title: name, tags: ['line2'].lock),
          template: t,
          bundle: SampleBundle(),
        ),
      );
      return store;
    }

    test('an empty project has one page and reads as a project', () async {
      final store = await made('Pump station');
      final p = store.state.views.projects.single;
      expect((p.id, p.title), ('pump-station', 'Pump station'));
      expect(p.tags, ['line2']);
      expect(p.pages, ['Overview']);
      expect(store.state.views.selectedProject, 'pump-station');
      final kept = (await ViewProjects(settings).read('pump-station'))!;
      final read = viewProjectOf(kept.docs[kept.manifest]!);
      expect(read.id, 'pump-station');
      expect(parseViewDoc(kept.docs[read.pages.single.doc]!).faults, isEmpty);
    });

    test('the same name again gets the next id', () async {
      final store = await made('Pump station');
      await store.dispatchAndWait(
        CreateViewProjectAction(const ViewProjectMeta(title: 'Pump station')),
      );
      expect(
        store.state.views.projects.map((p) => p.id),
        ['pump-station', 'pump-station-2'],
      );
    });

    test('a name with no letter or digit makes nothing', () async {
      final store = await made(' — ');
      expect(store.state.views.projects, isEmpty);
    });

    test('from the demo template: its pages under the new id', () async {
      final store = await made('North plant', t: ViewProjectTemplate.demoPlant);
      final p = store.state.views.projects.single;
      expect(p.id, 'north-plant');
      expect(p.pages, hasLength(2));
    });

    test('the filter lists drafts and published apart', () async {
      final store = await made('A');
      now = now.add(const Duration(minutes: 1));
      await store.dispatchAndWait(
        CreateViewProjectAction(const ViewProjectMeta(title: 'B')),
      );
      await store.dispatchAndWait(PublishViewProjectAction('a'));
      List<String> listed() => [
        for (final p in SelectViews(store.state).listedProjects) p.id,
      ];

      expect(listed(), ['b', 'a']);
      store.dispatchSync(SetViewProjectsFilterAction(.published));
      expect(listed(), ['a']);
      store.dispatchSync(SetViewProjectsFilterAction(.drafts));
      expect(listed(), ['b']);
    });

    test(
      'edit hands the draft to the lab; the next opening is samples',
      () async {
        final store = await made('Pump station');
        await store.dispatchAndWait(EditViewProjectAction('pump-station'));
        expect(store.state.views.sample, const ViewOrigin.kept('pump-station'));

        await store.dispatchAndWait(
          OpenViewsLabAction(catalog: const {}, bundle: SampleBundle()),
        );
        expect(viewNow(store.state.views).project?.id, 'pump-station');
        expect(labProjectOf(store.state.views)?.id, 'pump-station');
        expect(store.state.views.editing, isNull);

        store.dispatchSync(CloseViewsLabAction());
        await store.dispatchAndWait(
          OpenViewsLabAction(catalog: const {}, bundle: SampleBundle()),
        );
        expect(
          store.state.views.sample,
          const ViewOrigin.sample(ViewSample.demoPlant),
        );
      },
    );

    test('a run in Studio closes with its page, not after an edit', () async {
      final store = await made('Pump station');
      final kept = (await ViewProjects(settings).read('pump-station'))!;
      await store.dispatchAndWait(
        ShowViewProjectAction(
          contentOf(kept),
          catalog: const {},
          inStudio: true,
        ),
      );
      expect(store.state.views.running, isTrue);
      expect(SelectViews(store.state).keptOnScreen?.id, 'pump-station');

      await store.dispatchAndWait(EditViewProjectAction('pump-station'));
      final handed = store.state;
      store.dispatchSync(CloseViewRunAction());
      expect(identical(store.state, handed), isTrue);

      await store.dispatchAndWait(
        ShowViewProjectAction(
          contentOf(kept),
          catalog: const {},
          inStudio: true,
        ),
      );
      store.dispatchSync(CloseViewRunAction());
      expect(store.state.views.running, isFalse);
      expect(store.state.views.open, isFalse);
    });

    test('a pick again lets the project go', () async {
      final store = await made('A');
      store.dispatchSync(SetSelectedViewProjectAction('a'));
      expect(store.state.views.selectedProject, isNull);
    });
  });

  group('save to Studio', () {
    test('keeps the project on screen with its documents', () async {
      final store = await lab();
      store.dispatchSync(SetViewProjectAction(on: true));
      await store.dispatchAndWait(SaveViewProjectAction());

      expect(store.state.views.projects.map((p) => p.id), ['demo-plant']);
      expect(store.state.views.projects.single.created, now);
      final kept = await ViewProjects(settings).read('demo-plant');
      expect(kept?.manifest, 'demo-plant.project.json');
      expect(kept?.docs.keys, {
        'demo-plant.project.json',
        'demo-plant.a2ui.jsonl',
        'demo-device.a2ui.jsonl',
      });
    });

    test('a sample without a project saves nothing', () async {
      final store = await lab();
      store.dispatchSync(PickViewSampleAction(ViewSample.pumpStation));
      await store.dispatchAndWait(SaveViewProjectAction());

      expect(store.state.views.projects, isEmpty);
      expect(await ViewProjects(settings).list(), isEmpty);
    });

    test('saving again keeps the time it was first kept', () async {
      final store = await lab();
      store.dispatchSync(SetViewProjectAction(on: true));
      await store.dispatchAndWait(SaveViewProjectAction());
      final first = now;
      now = now.add(const Duration(hours: 1));
      await store.dispatchAndWait(SaveViewProjectAction());

      expect(store.state.views.projects.single.created, first);
    });

    test('the list is read at the start', () async {
      await ViewProjects(settings).save(
        const StoredProject(
          id: 'b',
          title: 'B',
          manifest: 'b.json',
          docs: {'b.json': '{}'},
        ),
        nowUs: 20,
      );
      await ViewProjects(settings).save(
        const StoredProject(
          id: 'a',
          title: 'A',
          manifest: 'a.json',
          docs: {'a.json': '{}'},
        ),
        nowUs: 10,
      );
      final state = await AppPersistor(settings).readState();

      expect(state?.views.projects.map((p) => p.id), ['a', 'b']);
    });
  });

  test('the tray names the first five projects kept', () {
    final projects = [
      for (var i = 0; i < 7; i++)
        StoredProjectEntry(id: 'p$i', title: 'P$i', createdUs: i),
    ];
    final state = AppState.initial().copyWith.views(
      projects: projectEntriesOf(projects),
    );

    expect(SelectViews(state).firstProjects.map((p) => p.id), [
      'p0',
      'p1',
      'p2',
      'p3',
      'p4',
    ]);
  });

  test('a preview window shows the project it was handed', () async {
    final store = await lab();
    final content = ViewProjectContent(
      id: 'plant',
      title: 'Plant',
      manifest: 'demo-plant.project.json',
      docs: {
        for (final f in [
          'demo-plant.project.json',
          'demo-plant.a2ui.jsonl',
          'demo-device.a2ui.jsonl',
        ])
          f: viewSample(f),
      }.lock,
    );
    await store.dispatchAndWait(
      ShowViewProjectAction(content, catalog: const {}),
    );

    final now = viewNow(store.state.views);
    expect(now.project?.title, 'Plant · demo');
    expect(now.doc.surfaceId, 'demo-plant');
    expect(store.state.views.grants, [
      const Grant(key: 'wy/plant/**', level: Perm.config),
    ]);
  });

  group('handoff', () {
    final gateway = gatewayOf('https://plant.local:8445')!;
    final handoff = PreviewHandoff(
      project: ViewProjectContent(
        id: 'plant',
        title: 'Plant',
        manifest: 'm.json',
        docs: {'m.json': '{}', 'p.jsonl': '{}'}.lock,
      ),
      gateway: GatewayHandoff(
        base: gateway,
        held: const GatewaySession(session: 'secret-bearer', exp: 99),
      ),
      pin: const CaPin(
        origin: 'https://plant.local:8445',
        ca: 'AAAA',
        code: '0123',
        site: 'plant',
      ),
      mode: ThemeMode.light,
      locale: 'uk',
    );

    test('reads back what it wrote', () {
      final read = previewHandoffOf(handoff.toWire());

      expect(read, isA<Valid<PreviewHandoff>>());
      final h = read.orNull!;
      expect(h.project, handoff.project);
      expect(h.gateway.base, gateway);
      expect(h.gateway.held, handoff.gateway.held);
      expect(h.pin, handoff.pin);
      expect(h.mode, ThemeMode.light);
      expect(h.locale, 'uk');
    });

    test('the token of Cloudflare Access crosses too, and is never said', () {
      final behind = PreviewHandoff(
        project: handoff.project,
        gateway: handoff.gateway,
        access: AccessToken.of('id.access', 'access-secret'),
        mode: ThemeMode.light,
        locale: 'uk',
      );
      final read = previewHandoffOf(
        behind.placed(window: 1, focused: false).toWire(),
      ).orNull!;
      expect(read.access?.secret, 'access-secret');
      expect('$read ${read.access}', isNot(contains('access-secret')));
    });

    test('never says the session', () {
      expect(handoff.toString(), isNot(contains('secret-bearer')));
      expect(handoff.gateway.toString(), isNot(contains('secret-bearer')));
    });

    test('the window and its focus cross too; none by default', () {
      expect(previewHandoffOf(handoff.toWire()).orNull!.focused, isFalse);
      final placed = previewHandoffOf(
        handoff.placed(window: 7, focused: true).toWire(),
      ).orNull!;
      expect(placed.window, 7);
      expect(placed.focused, isTrue);
    });

    test('a focus asked of the main engine reads back', () {
      final f = previewFocusOf(
        const PreviewFocus(id: 'plant', on: true).toWire(),
      );
      expect((f?.id, f?.on), ('plant', true));
      expect(previewFocusOf({'id': '', 'on': true}), isNull);
      expect(previewFocusOf({'id': 'plant'}), isNull);
    });

    test('a value without a session is no handoff', () {
      final wire = handoff.toWire()..remove('session');

      expect(previewHandoffOf(wire), isA<Invalid<PreviewHandoff>>());
      expect(previewHandoffOf('x'), isA<Invalid<PreviewHandoff>>());
    });
  });
}
