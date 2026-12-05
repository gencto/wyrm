// A kept project's preview window (docs/studio.md §7.9): the project's own
// frame, menu and page, nothing of Studio, and the lab's edits drawn
// without reopening it.
import 'package:app/connectors/view_preview_connector.dart';
import 'package:app/connectors/views_lab_page_connector.dart';
import 'package:app/preview_app.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/views/actions/open_view_page_action.dart';
import 'package:business/redux/views/actions/open_views_lab_action.dart';
import 'package:business/redux/views/actions/set_view_project_action.dart';
import 'package:business/redux/views/actions/set_view_source_action.dart';
import 'package:business/redux/views/actions/show_view_project_action.dart';
import 'package:business/redux/views/actions/update_view_project_action.dart';
import 'package:business/wyrm/decode/preview_handoff.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/view_project_content.dart';
import 'package:ui/pages/views_lab_page.dart';
import 'package:ui/shell/window_bar.dart';
import 'package:ui/views/view_preview.dart';
import 'package:ui/views/view_project_shell.dart';

import '../../business/test/support/fake_wyrm.dart';
import '../../business/test/support/view_samples.dart';

const _overview = 'demo-plant.a2ui.jsonl';
const _d1 = 'wy/plant/downstream/bacnet/sim/d1';

/// The overview page with one more line: a Text under the root.
final _edited =
    '${viewSample(_overview).trimRight()}\n'
    '{"version": "v0.9.1", "updateComponents": {"surfaceId": "demo-plant", '
    '"components": [{"id": "root", "component": "Column", '
    '"children": ["note"]}, {"id": "note", "component": "Text", '
    '"text": "Edited in the lab"}]}}\n';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<Store<AppState>> store() async {
    final session = FakeSession(
      who: identityOf(
        subject: 'user:olena',
        site: 'plant',
        roles: const ['admin'],
        max: 'config',
        grants: const [('wy/plant/**', 'config')],
      ),
    );
    final s = fakeStore(login: FakeLogin(session: session));
    await depsOf(s).attach(session);
    return s;
  }

  /// The main engine's lab with the demo plant's project on.
  Future<Store<AppState>> lab() async {
    final s = await store();
    await s.dispatchAndWait(
      OpenViewsLabAction(catalog: const {}, bundle: SampleBundle()),
    );
    s.dispatchSync(SetViewProjectAction(on: true));
    return s;
  }

  Future<Store<AppState>> preview(WidgetTester tester) async {
    late Store<AppState> p;
    await tester.runAsync(() async {
      final main = await lab();
      p = await store();
      await p.dispatchAndWait(
        ShowViewProjectAction(
          SelectViews(main.state).labProject!,
          catalog: const {},
        ),
      );
    });
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1440, 900);
    addTearDown(tester.view.reset);
    await tester.pumpWidget(StoreProvider(store: p, child: const PreviewApp()));
    await tester.pump();
    return p;
  }

  testWidgets('the preview draws the project and nothing of Studio', (
    tester,
  ) async {
    await preview(tester);

    expect(find.byType(ViewPreviewConnector), findsOneWidget);
    expect(find.byType(ViewProjectShell), findsOneWidget);
    expect(find.text('Plant · demo'), findsWidgets);
    // nothing of the lab, of the editor or of Studio's frame
    expect(find.byType(ViewsLabPageConnector), findsNothing);
    expect(find.byType(ViewsLabPage), findsNothing);
    expect(find.byType(WindowBar), findsNothing);
    for (final word in [
      S.current.viewsSample.toUpperCase(),
      S.current.viewsPaste.toUpperCase(),
      S.current.viewsTabChecks,
      S.current.viewsSaveProject,
      S.current.viewsProject,
    ]) {
      expect(find.text(word), findsNothing, reason: word);
    }
  });

  testWidgets('an edit in the lab is drawn, the page and stack stay', (
    tester,
  ) async {
    final p = await preview(tester);
    p.dispatchSync(OpenViewPageAction('device', params: {'device': _d1}));
    await tester.pump();
    final stack = p.state.views.stack;
    expect(find.text('Edited in the lab'), findsNothing);

    // the lab of the main engine edits the overview, the window is told
    late ViewProjectContent edited;
    await tester.runAsync(() async {
      final main = await lab();
      main.dispatchSync(SetViewSourceAction(_edited));
      edited = viewProjectContentOf(
        projectWireOf(SelectViews(main.state).labProject!),
      ).orNull!;
    });
    p.dispatchSync(UpdateViewProjectAction(edited));
    await tester.pump();

    expect(p.state.views.stack, stack);
    expect(find.byType(ViewPreview), findsOneWidget);

    // back on the overview, the edit is drawn
    await tester.tap(find.text('Overview').first);
    await tester.pump();
    expect(find.text('Edited in the lab'), findsOneWidget);
  });
}
