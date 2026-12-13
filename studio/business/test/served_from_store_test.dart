// What Studio's viewer server sends for a project of its store
// (ADR 0057): the last published version, to a viewer it is open to.
import 'package:business/dependencies.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_share_action.dart';
import 'package:business/redux/views/actions/show_view_share_action.dart';
import 'package:business/redux/views/actions/unpublish_view_project_action.dart';
import 'package:business/wyrm/views/served_project.dart';
import 'package:business/wyrm/views/view_access.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_share_fault.dart';
import 'package:storage/storage.dart';

import 'support/fake_wyrm.dart';

const _anyone = ProjectViewer();
const _ot = ProjectViewer(groups: ['ot']);
const _admin = ProjectViewer(admin: true);

void main() {
  test('a project is served once published, to whom it is open, until '
      'it is unpublished', () async {
    final store = fakeStore(
      settings: InMemoryKeyValueStorage(),
      clock: () => DateTime.utc(2026, 12, 14, 10),
    );
    final deps = store.dependencies! as AppDependencies;
    await store.dispatchAndWait(
      CreateViewProjectAction(
        ViewProjectMeta(title: 'Boiler', groups: ['ot'].lock, writes: true),
      ),
    );
    expect(await deps.servedProject('boiler', _admin), isNull);
    expect(await deps.servedProject('none', _admin), isNull);

    await store.dispatchAndWait(PublishViewProjectAction('boiler'));
    final text = await deps.servedProject('boiler', _ot);
    final served = servedViewOf(text!);
    expect(served?.project.id, 'boiler');
    expect(served?.writes, isTrue);
    expect(await deps.servedProject('boiler', _admin), isNotNull);
    expect(await deps.servedProject('boiler', _anyone), isNull);

    await store.dispatchAndWait(UnpublishViewProjectAction('boiler'));
    expect(await deps.servedProject('boiler', _admin), isNull);
  });

  test('Share views is kept in the settings; what the server does is '
      'shown beside it', () async {
    final settings = InMemoryKeyValueStorage();
    final store = fakeStore(settings: settings);
    expect(store.state.views.share.on, isFalse);

    await store.dispatchAndWait(SetViewShareAction(on: true));
    expect(store.state.views.share.on, isTrue);
    expect(await settings.get<bool>(SetViewShareAction.key), isTrue);
    // Nobody is logged in: no port, no fault.
    expect(store.state.views.share.port, isNull);
    expect(store.state.views.share.linkOf('boiler'), isNull);

    store.dispatchSync(ShowViewShareAction(port: 8480));
    expect(
      store.state.views.share.linkOf('a b'),
      'http://127.0.0.1:8480/viewer/a%20b',
    );
    store.dispatchSync(ShowViewShareAction(fault: ViewShareFault.portBusy));
    expect(store.state.views.share.port, isNull);
    expect(store.state.views.share.on, isTrue);

    await store.dispatchAndWait(SetViewShareAction(on: false));
    expect(await settings.get<bool>(SetViewShareAction.key), isFalse);
  });
}
