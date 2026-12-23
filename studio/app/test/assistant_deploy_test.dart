import 'package:app/navigation/app_router.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../../business/test/support/catalog_0229.dart';
import 'support/assistant_app.dart';

/// The card of a step that deploys a flow: what the person reads before
/// approving it, and the way to the flow editor.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  const open = 'Open in the flow editor';

  Finder contains(String t) => find.textContaining(t, findRichText: true);

  testWidgets('the card says what the flow is, commands and reads, and the '
      'editor gets it as a draft', (tester) async {
    final app = AssistantApp()..task('t-1', deployRecord());
    app.api.invokes['wy/central/dataflows ▸ node_types'] = [
      Value.from(catalog0229()),
    ];
    await app.pump(tester, selected: 't-1');

    expect(contains('co2'), findsWidgets);
    expect(contains('changes version 3'), findsOneWidget);
    expect(contains('Commands 1 target; you sign for it'), findsOneWidget);
    expect(contains('downstream/ahu/damper/~set'), findsOneWidget);
    expect(contains('Reads 1 key'), findsOneWidget);
    expect(contains('downstream/ahu/**'), findsOneWidget);

    createAppRouter(app.store);
    await tester.ensureVisible(find.text(open));
    await tester.tap(find.text(open));
    await app.settle(tester);
    final e = app.store.state.flowEditor;
    expect((e.flowId, e.version, e.dirty), ('co2', 3, true));
    expect(app.calls('deploy'), isEmpty);
  });

  testWidgets('a person without the right to a command target cannot '
      'approve the step', (tester) async {
    final app = AssistantApp(
      grants: const [
        ('wy/central/dataflows/**', 'config'),
        ('wy/central/**', 'read'),
      ],
    )..task('t-1', deployRecord(base: null));
    await app.pump(tester, selected: 't-1');

    expect(contains('new flow'), findsOneWidget);
    final tick = tester.widget<Checkbox>(find.byType(Checkbox));
    expect((tick.value, tick.onChanged), (false, null));
    expect(
      find.byTooltip('needs write on downstream/ahu/damper/~set'),
      findsOneWidget,
    );
  });

  testWidgets('a definition the editor cannot draw is not offered to it', (
    tester,
  ) async {
    final app = AssistantApp()..task('t-1', deployRecord(reads: false));
    await app.pump(tester, selected: 't-1');

    expect(
      find.byTooltip(RegExp('^The flow editor cannot draw this definition')),
      findsOneWidget,
    );
  });
}
