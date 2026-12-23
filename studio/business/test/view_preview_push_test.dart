// A preview window follows the views lab (docs/studio.md §7.9): an edit of
// the project in the lab reaches the preview's state after a pause, a
// document that does not read leaves the last good one, and the page on
// screen and the back stack stay while the page is still there.
import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/set_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_source_action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/redux/views/actions/update_view_project_action.dart';
import 'package:business/wyrm/decode/preview_handoff.dart';
import 'package:business/wyrm/views/preview_push.dart';
import 'package:business/wyrm/views/view_now.dart';
import 'package:business/wyrm/views/view_shell.dart';
import 'package:fake_async/fake_async.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_alarm_level.dart';
import 'package:models/view_check_level.dart';
import 'package:models/view_place.dart';
import 'package:models/view_project_content.dart';
import 'package:storage/storage.dart' show InMemoryKeyValueStorage;

import 'support/fake_wyrm.dart';
import 'support/view_samples.dart';

const _manifest = 'demo-plant.project.json';
const _overview = 'demo-plant.a2ui.jsonl';
const _device = 'demo-device.a2ui.jsonl';
const _d1 = 'wy/plant/downstream/bacnet/sim/d1';

/// The overview page with one more line: a Text under the root.
final _overviewEdited =
    '${viewSample(_overview).trimRight()}\n'
    '{"version": "v0.9.1", "updateComponents": {"surfaceId": "demo-plant", '
    '"components": [{"id": "note", "component": "Text", '
    '"text": "Edited"}]}}\n';

void main() {
  Future<Store<AppState>> store() async {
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
      settings: InMemoryKeyValueStorage(),
    );
    await depsOf(store).attach(session);
    return store;
  }

  /// The main engine: the lab with the demo plant's project on.
  Future<Store<AppState>> lab() async {
    final s = await store();
    await s.dispatchAndWait(
      OpenViewsLabAction(catalog: const {}, bundle: SampleBundle()),
    );
    s.dispatchSync(SetViewProjectAction(on: true));
    return s;
  }

  /// A preview window's engine showing [content].
  Future<Store<AppState>> preview(ViewProjectContent content) async {
    final s = await store();
    await s.dispatchAndWait(ShowViewProjectAction(content, catalog: const {}));
    return s;
  }

  /// What crosses the window channel, read back as the preview reads it.
  ViewProjectContent overWire(ViewProjectContent p) =>
      viewProjectContentOf(projectWireOf(p)).orNull!;

  test('a project nobody waits for any more is not shown', () async {
    final s = await store();
    final before = s.state;
    final project = SelectViews((await lab()).state).labProject!;
    var waited = true;
    final done = s.dispatchAndWait(
      ShowViewProjectAction(
        project,
        catalog: const {},
        still: () => waited,
      ),
    );
    waited = false;
    await done;
    expect(s.state.views, before.views);
  });

  group('the lab edits its project', () {
    test('Show with Project on puts the draft into the page', () async {
      final s = await lab();
      s.dispatchSync(SetViewSourceAction(_overviewEdited));

      expect(s.state.views.docs[_overview], _overviewEdited);
      expect(s.state.views.project, isTrue);
      final held = SelectViews(s.state).labProject;
      expect(held?.id, 'demo-plant');
      expect(held?.docs[_overview], _overviewEdited);
      expect(viewNow(s.state.views).doc.components.keys, contains('note'));
    });

    test('a manifest goes into the manifest, the page stays', () async {
      final s = await lab();
      s.dispatchSync(OpenViewPageAction('device', params: {'device': _d1}));
      final renamed = viewSample(
        _manifest,
      ).replaceFirst('"Plant · demo"', '"Plant · edited"');
      s.dispatchSync(SetViewSourceAction(renamed));

      expect(s.state.views.docs[_manifest], renamed);
      expect(s.state.views.docs[_overview], viewSample(_overview));
      expect(s.state.views.stack.last.page, 'device');
      expect(SelectViews(s.state).labProject?.title, 'Plant · edited');
    });

    test('Show with Project off shows the text alone', () async {
      final s = await lab()
        ..dispatchSync(SetViewProjectAction(on: false))
        ..dispatchSync(SetViewSourceAction(_overviewEdited));

      expect(s.state.views.project, isFalse);
      expect(s.state.views.docs[_overview], viewSample(_overview));
    });
  });

  group('push', () {
    test('a burst of edits is handed on once, after the pause', () async {
      final s = await lab();
      fakeAsync((async) {
        final states = StreamController<AppState>(sync: true);
        addTearDown(states.close);
        final sent = <ViewProjectContent>[];
        final push = PreviewPush(
          states: states.stream,
          now: s.state,
          send: sent.add,
        );
        s.dispatchSync(SetViewSourceAction('${_overviewEdited}x'));
        states.add(s.state);
        async.elapse(const Duration(milliseconds: 100));
        s.dispatchSync(SetViewSourceAction(_overviewEdited));
        states.add(s.state);
        async.elapse(const Duration(milliseconds: 200));
        expect(sent, isEmpty);

        async.elapse(const Duration(milliseconds: 60));
        expect(sent, hasLength(1));
        expect(sent.single.docs[_overview], _overviewEdited);

        // the same project again: nothing to hand on
        states.add(s.state);
        async.elapse(previewPushWait * 2);
        expect(sent, hasLength(1));
        unawaited(push.cancel());
      });
    });

    test('an edit undone in the pause hands nothing on', () async {
      final s = await lab();
      fakeAsync((async) {
        final states = StreamController<AppState>(sync: true);
        addTearDown(states.close);
        final sent = <ViewProjectContent>[];
        final push = PreviewPush(
          states: states.stream,
          now: s.state,
          send: sent.add,
        );
        s.dispatchSync(SetViewSourceAction(_overviewEdited));
        states.add(s.state);
        s.dispatchSync(SetViewSourceAction(viewSample(_overview)));
        states.add(s.state);
        async.elapse(previewPushWait * 2);
        expect(sent, isEmpty);
        unawaited(push.cancel());
      });
    });

    test('a changed document reaches the preview', () async {
      final main = await lab();
      final p = await preview(SelectViews(main.state).labProject!);
      expect(
        viewNow(p.state.views).doc.components.keys,
        isNot(contains('note')),
      );

      main.dispatchSync(SetViewSourceAction(_overviewEdited));
      p.dispatchSync(
        UpdateViewProjectAction(overWire(SelectViews(main.state).labProject!)),
      );

      expect(p.state.views.docs[_overview], _overviewEdited);
      expect(viewNow(p.state.views).doc.components.keys, contains('note'));
    });

    test('an edit of a page with parameters reaches the preview', () async {
      final main = await lab();
      final p = await preview(SelectViews(main.state).labProject!);
      p.dispatchSync(OpenViewPageAction('device', params: {'device': _d1}));
      main.dispatchSync(
        OpenViewPageAction('device', params: {'device': _d1}),
      );
      final edited =
          '${viewSample(_device).trimRight()}\n'
          '{"version": "v0.9.1", "updateComponents": {"surfaceId": "device", '
          '"components": [{"id": "note", "component": "Text", '
          '"text": {"path": "{device}/name"}}]}}\n';

      main.dispatchSync(SetViewSourceAction(edited));
      expect(main.state.views.docs[_device], edited);
      p.dispatchSync(
        UpdateViewProjectAction(overWire(SelectViews(main.state).labProject!)),
      );

      expect(p.state.views.docs[_device], edited);
      expect(p.state.views.stack.last.page, 'device');
      expect(viewNow(p.state.views).doc.components.keys, contains('note'));
    });

    test('a document that does not read keeps the last good one', () async {
      final main = await lab();
      final p = await preview(SelectViews(main.state).labProject!);
      main.dispatchSync(SetViewSourceAction(_overviewEdited));
      p.dispatchSync(
        UpdateViewProjectAction(overWire(SelectViews(main.state).labProject!)),
      );
      final good = p.state;

      main.dispatchSync(SetViewSourceAction('{"version": "v0.9.1", oops'));
      expect(
        SelectViews(main.state).shownChecks.map((c) => c.level),
        contains(ViewCheckLevel.bad),
      );
      p.dispatchSync(
        UpdateViewProjectAction(overWire(SelectViews(main.state).labProject!)),
      );

      expect(p.state, same(good));
      expect(p.state.views.docs[_overview], _overviewEdited);
    });

    test('a manifest that does not read keeps the last good one', () async {
      final main = await lab();
      final content = SelectViews(main.state).labProject!;
      final p = await preview(content);
      final broken = content.copyWith(
        docs: content.docs.add(_manifest, '{"wyrm_views": 1, "pages": "x"}'),
      );

      p.dispatchSync(UpdateViewProjectAction(overWire(broken)));

      expect(p.state.views.docs[_manifest], viewSample(_manifest));
      expect(viewNow(p.state.views).project?.title, 'Plant · demo');
    });

    test('the page on screen and the back stack stay', () async {
      final main = await lab();
      final p = await preview(SelectViews(main.state).labProject!);
      p.dispatchSync(OpenViewPageAction('device', params: {'device': _d1}));
      final stack = p.state.views.stack;
      expect(stack.map((e) => e.page), ['overview', 'device']);

      main.dispatchSync(SetViewSourceAction(_overviewEdited));
      p.dispatchSync(
        UpdateViewProjectAction(overWire(SelectViews(main.state).labProject!)),
      );

      expect(p.state.views.stack, stack);
      expect(p.state.views.docs[_overview], _overviewEdited);
    });

    test('a page no longer in the manifest goes home', () async {
      final main = await lab();
      final content = SelectViews(main.state).labProject!;
      final p = await preview(content);
      p.dispatchSync(OpenViewPageAction('device', params: {'device': _d1}));
      final onePage = viewSample(_manifest)
          .replaceFirst(
            RegExp(r',\s*\{\s*"id": "device"[\s\S]*?\}\s*\}\s*\}'),
            '',
          )
          .replaceFirst(
            RegExp(r',\s*\{\s*"label": "BACnet[\s\S]*?\}\s*\}'),
            '',
          );

      p.dispatchSync(
        UpdateViewProjectAction(
          overWire(
            content.copyWith(docs: content.docs.add(_manifest, onePage)),
          ),
        ),
      );

      expect(p.state.views.docs[_manifest], onePage);
      expect(p.state.views.stack, isEmpty);
      expect(viewNow(p.state.views).place, const ViewPlace(page: 'overview'));
    });

    test('another project is not this preview', () async {
      final main = await lab();
      final content = SelectViews(main.state).labProject!;
      final p = await preview(content);
      final before = p.state;

      p.dispatchSync(
        UpdateViewProjectAction(
          content.copyWith(
            id: 'other',
            docs: content.docs.add(_overview, _overviewEdited),
          ),
        ),
      );

      expect(p.state, same(before));
    });
  });

  group('shell', () {
    test('the menu, the crumbs and the badges of the project', () async {
      final s = await lab();
      s.dispatchSync(OpenViewPageAction('device', params: {'device': _d1}));
      final shell = SelectViews(
        s.state.copyWith.views(
          children: {
            'wy/plant/downstream/bacnet/sim': ['d1'].lock,
          }.lock,
          alarms: {'$_d1/temp': ViewAlarmLevel.bad}.lock,
        ),
      ).shell!;

      expect(shell.title, 'Plant · demo');
      expect(shell.crumbs, ['Overview', 'BACnet devices › Device d1']);
      expect(shell.items.first.link, 'overview');
      final group = shell.items[1];
      expect(group.link, isNull);
      expect(group.label, 'BACnet devices');
      final d1 = group.children.single;
      expect(d1.label, 'd1');
      expect(d1.selected, isTrue);
      expect(d1.badge.count, 1);
      expect(d1.badge.worst, ViewAlarmLevel.bad);
      expect(shell.alarms, 1);
      expect(shell.rotation, 2);
      expect(shell.rotationAt, 1);
    });

    test('a menu link opens its page from the root', () async {
      final s = await lab();
      s.dispatchSync(
        OpenViewPageAction.menu(viewPageLink('device', {'device': _d1})),
      );

      expect(s.state.views.stack.map((p) => p.page), ['overview', 'device']);
      expect(s.state.views.stack.last.params['device'], _d1);
    });

    test('a manifest that does not read is the first check', () async {
      final s = await lab();
      s.dispatchSync(SetViewSourceAction('{"wyrm_views": 2}'));

      final checks = SelectViews(s.state).shownChecks;
      expect(checks.first.level, ViewCheckLevel.bad);
      expect(SelectViews(s.state).shell, isNull);
      expect(SelectViews(s.state).problems, greaterThan(0));
    });
  });
}
