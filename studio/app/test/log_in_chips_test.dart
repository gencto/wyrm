import 'package:app/connectors/log_in_page_connector.dart';
import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/wyrm/session.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/answer_fault.dart';
import 'package:ui/containers/broker_card.dart';
import 'package:ui/theme/common.dart';

import '../../business/test/support/fake_wyrm.dart';

/// docs/design/specs/login.md §3.1 "Gateway labels", through the connector:
/// five gateways on one computer are five rows told apart by their port.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  const ports = [8444, 8445, 8446, 18448, 18449];

  testWidgets('five recent gateways on 127.0.0.1: one label per port', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1440, 1000);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    final store = fakeStore(
      login: FakeLogin(
        answer: const GatewayProbe.noAnswer(AnswerFault.timedOut()),
      ),
      initial: AppState.initial().copyWith.login(
        gateway: 'http://127.0.0.1:8446',
        choosing: true,
        recent: [for (final p in ports) 'http://127.0.0.1:$p'].lock,
      ),
    );
    await tester.pumpWidget(
      StoreProvider<AppState>(
        store: store,
        child: MaterialApp(
          theme: darkTheme(),
          localizationsDelegates: const [S.delegate],
          home: const LogInPageConnector(),
        ),
      ),
    );
    // the probes on open answer at once; the page's loops never settle
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 100));

    final rows = tester.widgetList<BrokerRow>(find.byType(BrokerRow));
    expect(
      [for (final r in rows) r.vm.name],
      [
        for (final p in ports) '127.0.0.1:$p',
      ],
    );
    // the host is the name here: said once
    expect(
      {for (final r in rows) r.vm.detail},
      {'no answer'},
    );
    expect(rows.singleWhere((r) => r.vm.current).vm.name, '127.0.0.1:8446');
  });
}
