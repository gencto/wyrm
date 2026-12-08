// A kept project running inside Studio (board *Open in Studio*): Studio's
// bar over the project's own frame, and leaving the page closes the run.
import 'package:app/connectors/view_run_page_connector.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/views/actions/create_view_project_action.dart';
import 'package:business/redux/views/actions/publish_view_project_action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/wyrm/views/view_projects.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_meta.dart';
import 'package:models/view_project_template.dart';
import 'package:storage/storage.dart';
import 'package:ui/theme/common.dart';
import 'package:ui/views/view_preview.dart';
import 'package:ui/views/view_project_shell.dart';

import '../../business/test/support/fake_wyrm.dart';
import '../../business/test/support/view_samples.dart';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  testWidgets('the bar names the project, the site and its state', (
    tester,
  ) async {
    final settings = InMemoryKeyValueStorage();
    final session = FakeSession(
      who: identityOf(
        subject: 'user:olena',
        site: 'plant',
        roles: const ['admin'],
        max: 'config',
        grants: const [('wy/plant/**', 'config')],
      ),
    );
    final store = fakeStore(
      login: FakeLogin(session: session),
      settings: settings,
    );
    await tester.runAsync(() async {
      await depsOf(store).attach(session);
      await store.dispatchAndWait(
        CreateViewProjectAction(
          const ViewProjectMeta(title: 'North plant'),
          template: ViewProjectTemplate.demoPlant,
          bundle: SampleBundle(),
        ),
      );
      await store.dispatchAndWait(PublishViewProjectAction('north-plant'));
      final kept = (await ViewProjects(settings).read('north-plant'))!;
      await store.dispatchAndWait(
        ShowViewProjectAction(
          contentOf(kept),
          catalog: const {},
          inStudio: true,
        ),
      );
    });
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1440, 900);
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      StoreProvider(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          home: const ViewRunPageConnector(),
        ),
      ),
    );
    await tester.pump();

    final bar = tester.widget<ViewPreview>(find.byType(ViewPreview)).bar!;
    expect(bar.name, 'North plant');
    expect(bar.status, 'v1 published');
    expect(find.text('Full screen'), findsOneWidget);
    expect(find.text('Edit'), findsOneWidget);
    expect(find.byType(ViewProjectShell), findsOneWidget);
    expect(store.state.views.readOnly, isTrue);

    // Leaving the page ends the run.
    await tester.pumpWidget(const SizedBox());
    expect(store.state.views.running, isFalse);
    expect(depsOf(store).viewBridge.subscribed, isEmpty);
  });
}
