// *Viewer server…* (ADR 0078): this Studio registered at the gateway in
// use, changed and removed there, over a fake gateway.
import 'dart:io';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/register_viewer_server_action.dart';
import 'package:business/redux/views/actions/remove_viewer_server_action.dart';
import 'package:business/redux/views/actions/retrieve_viewer_server_action.dart';
import 'package:business/redux/views/actions/set_viewer_server_enabled_action.dart';
import 'package:business/wyrm/failures.dart';
import 'package:business/wyrm/views/viewer_tls.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/error_hint.dart';
import 'package:models/viewer_record_problem.dart';
import 'package:storage/storage.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

void main() {
  late Directory root;
  late InMemoryKeyValueStorage settings;
  late FakeSession session;
  late Store<AppState> store;

  FakeViewers viewers() => session.viewers as FakeViewers;

  setUp(() async {
    HttpOverrides.global = null;
    root = Directory.systemTemp.createTempSync('viewers');
    settings = InMemoryKeyValueStorage();
    session = FakeSession();
    // the fake reads no request: every one is of the same key until a test
    // says another
    viewers().keyOf = (_) => throw StateError('no key yet');
    final login = FakeLogin(session: session)
      ..info_ = const GatewayInfo(
        site: 'central',
        version: '0.5.0',
        tls: true,
        features: GatewayFeatures(viewers: true),
      );
    store = fakeStore(
      initial: AppState.initial().copyWith.site(admin: true),
      settings: settings,
      login: login,
      viewerRoot: root.path,
    );
    final deps = depsOf(store);
    await deps.attach(session);
    // a fake session is no gateway's, so the service is pointed at it here
    await deps.viewerShare.attach(
      session.base.uri,
      HttpClient.new,
      info: () => login.info(session.base),
    );
    await deps.viewerShare.refresh();
    viewers().keyOf = (_) => deps.viewerShare.newRequest().keySha256;
  });

  tearDown(() async {
    await depsOf(store).viewerShare.dispose();
    root.deleteSync(recursive: true);
  });

  Future<Object?> register([
    List<String> names = const ['desk.example'],
  ]) async {
    final status = await store.dispatchAndWait(
      RegisterViewerServerAction(name: 'desk', names: names),
    );
    return status.originalError;
  }

  Future<List<KeptViewerServer>> kept() => ViewerServers(settings).read();

  test('the gateway offers it; registered, the record and what stands in '
      "the state are the gateway's", () async {
    expect(store.state.views.share.offered, isTrue);
    expect(store.state.views.share.record, isNull);
    expect(await register(), isNull);
    expect(viewers().calls, ['add desk']);
    expect(viewers().records.single.port, store.state.views.share.portSetting);
    final record = store.state.views.share.record!;
    expect(record.id, viewers().records.single.id);
    expect(record.names, ['desk.example']);
    expect(record.caFingerprint, certificateFingerprint(viewers().ca));
    expect((await kept()).single.site, 'central');
  });

  test('registered again, the new record serves and the old one goes from '
      'the gateway', () async {
    await register();
    final old = store.state.views.share.record!.id;
    expect(await register(const ['other.example']), isNull);
    final now = viewers().records.single;
    expect(now.names, ['other.example']);
    expect(now.id, isNot(old));
    expect(store.state.views.share.record?.id, now.id);
    expect(viewers().calls.last, 'remove $old');
    expect(await kept(), hasLength(1));
  });

  test(
    'a record of the same key left by a lost answer is made again',
    () async {
      final key = depsOf(store).viewerShare.newRequest().keySha256;
      viewers().records.add(
        GatewayViewer(
          id: 'lost',
          name: 'desk',
          names: const ['old.example'],
          port: 1,
          by: 'user:admin',
          at: 0,
          enabled: true,
          keySha256: key,
        ),
      );
      expect(await register(), isNull);
      expect(viewers().calls, ['add desk', 'list', 'remove lost', 'add desk']);
      expect(viewers().records.single.names, ['desk.example']);
    },
  );

  test('a refused name is named; nothing is kept', () async {
    viewers().fails['add'] = FakeViewers.refusedAs(
      'name_refused',
      name: 'desk.example',
    );
    final e = await register();
    expect(
      (e! as StudioException).error.hint,
      const ErrorHint.viewerNameRefused('desk.example'),
    );
    expect(store.state.views.share.record, isNull);
    expect(await kept(), isEmpty);
  });

  test('disabled and enabled; removed here also when the gateway has it no '
      'more', () async {
    await register();
    await store.dispatchAndWait(SetViewerServerEnabledAction(enabled: false));
    expect(viewers().records.single.enabled, isFalse);
    expect(store.state.views.share.record?.enabled, isFalse);
    await store.dispatchAndWait(SetViewerServerEnabledAction(enabled: true));
    expect(store.state.views.share.record?.enabled, isTrue);

    viewers().records.clear();
    await store.dispatchAndWait(RetrieveViewerServerAction());
    expect(
      store.state.views.share.record?.problem,
      ViewerRecordProblem.refused,
    );
    final status = await store.dispatchAndWait(RemoveViewerServerAction());
    expect(status.originalError, isNull);
    expect(store.state.views.share.record, isNull);
    expect(await kept(), isEmpty);
  });

  test('a removal the gateway refuses leaves the record', () async {
    await register();
    viewers().fails['remove'] = WyrmException.of(
      Status.permissionDenied,
      'no',
    );
    final status = await store.dispatchAndWait(RemoveViewerServerAction());
    expect(status.originalError, isA<StudioException>());
    expect(store.state.views.share.record, isNotNull);
  });
}
