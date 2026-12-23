// *Studio for Claude* (ADR 0079) over a store: a client is added, its token
// is shown by the dialog and by nothing else, and a removed client goes.
import 'package:app/connectors/toast_stack_connector.dart';
import 'package:app/dialogs/studio_mcp_dialogs.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/studio_mcp/actions/set_studio_setting_action.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/json_value.dart';
import 'package:models/studio_setting.dart';
import 'package:ui/containers/command_card.dart';
import 'package:ui/theme/common.dart';

import '../../business/test/support/fake_wyrm.dart';

void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<Store<AppState>> open(WidgetTester tester) async {
    tester.view
      ..devicePixelRatio = 1
      ..physicalSize = const Size(1440, 1400);
    addTearDown(tester.view.reset);
    final store = fakeStore();
    await tester.pumpWidget(
      StoreProvider(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          home: Scaffold(
            body: Builder(
              builder: (context) => Stack(
                fit: StackFit.expand,
                children: [
                  Align(
                    alignment: Alignment.topLeft,
                    child: TextButton(
                      onPressed: () => showStudioMcp(context),
                      child: const Text('open'),
                    ),
                  ),
                  const Positioned(
                    right: 0,
                    bottom: 0,
                    child: ToastStackConnector(),
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
    return store;
  }

  testWidgets('a client is added, shown its token once, and removed', (
    tester,
  ) async {
    final store = await open(tester);
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.text('No client yet.'), findsOneWidget);

    await tester.enterText(
      find.byKey(const ValueKey('mcp-client-name')),
      'Claude Code',
    );
    await tester.pump();
    await tester.tap(find.text('Add client'));
    await tester.pumpAndSettle();

    final cards = [
      for (final c in tester.widgetList<CommandCard>(find.byType(CommandCard)))
        c.vm.code,
    ];
    final token = cards.last;
    expect(
      cards.first,
      'claude mcp add --transport http wyrm-studio http://127.0.0.1:8481/mcp '
      "--header 'Authorization: Bearer \${WYRM_STUDIO_TOKEN}'\n"
      'read -rs WYRM_STUDIO_TOKEN && export WYRM_STUDIO_TOKEN',
    );
    // it would stay in the shell's history and in the list of processes
    expect(cards.first, isNot(contains(token)));
    expect(store.state.studioMcp.clients.single.name, 'Claude Code');
    expect(store.state.toString(), isNot(contains(token)));

    // closed and opened again: the token is gone
    await tester.tapAt(const Offset(5, 1300));
    await tester.pumpAndSettle();
    await tester.tap(find.text('open'));
    await tester.pumpAndSettle();
    expect(find.byType(CommandCard), findsNothing);
    expect(find.text('Claude Code'), findsWidgets);

    await tester.tap(find.text('Remove'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Remove').last);
    await tester.pumpAndSettle();
    expect(store.state.studioMcp.clients, isEmpty);
    expect(find.text('No client yet.'), findsOneWidget);
  });

  testWidgets('a setting a client changed is undone from its notice', (
    tester,
  ) async {
    final store = await open(tester);
    final before = store.state.theme.mode;
    await store.dispatchAndWait(
      SetStudioSettingAction(
        StudioSetting.theme,
        const JsonText('light'),
        client: 'Claude Code',
      ),
    );
    await tester.pump();
    expect(store.state.theme.mode, isNot(before));
    expect(find.text('Claude Code changed a setting: theme'), findsOneWidget);
    await tester.tap(find.text('Undo'));
    await tester.pumpAndSettle();
    expect(store.state.theme.mode, before);
    expect(find.text('Undo'), findsNothing);
  });
}
