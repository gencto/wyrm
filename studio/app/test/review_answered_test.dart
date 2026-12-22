import 'package:app/navigation/app_router.dart';
import 'package:business/redux/changes/actions/set_open_action.dart';
import 'package:business/redux/nodes/actions/add_nodes_action.dart';
import 'package:business/redux/nodes/actions/stage_invoke_action.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/explorer_tab.dart';
import 'package:models/node_info.dart';
import 'package:ui/overlays/review_panel.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/screen_app.dart';

const plant = 'wy/plant';
const dev = '$plant/downstream/modbus/tcp/plc1';

/// An applied action that answered is said where the user looks after
/// Apply: the review drawer stays open, though nothing is staged, and lists
/// it with `Show`, which puts its answer on screen in Explorer. One test:
/// the app's router is built once per test file.
void main() {
  testWidgets('Apply lists the action that answered; Show opens its answer '
      'in Explorer', (t) async {
    final app = ScreenApp();
    await app.logIn(t);
    app
      ..ignoreOverflow()
      ..api.metas[dev] = NodeMeta(
        actions: {
          'export': ActionMeta(level: Perm.config),
        },
      )
      ..api.invokes['$dev ▸ export'] = [
        Value.from({'format': 'wyrm-driver-branch/1', 'name': 'plc1'}),
      ];
    await app.pumpInStudio(t, const FlowsRoute());
    app.store
      ..dispatchSync(StageInvokeAction(dev, 'export', const {}))
      ..dispatchSync(SetOpenAction(true));
    await app.settle(t);

    await t.tap(find.text('Apply 1 change'));
    await app.settle(t);

    final panel = find.byType(ReviewPanel);
    expect(app.store.state.changes.view, isEmpty);
    expect(panel, findsOneWidget, reason: 'open for the answer');
    expect(
      app.words(t, panel),
      containsAll([
        'No staged changes',
        'Export answered',
        'selectable: …/tcp/plc1',
        'Show',
      ]),
    );

    await t.tap(find.descendant(of: panel, matching: find.text('Show')));
    await app.settle(t);

    expect(app.top, ExplorerRoute.name);
    expect(panel, findsNothing);
    final n = app.store.state.nodes;
    expect(
      (n.selectedNode, n.tab, n.action),
      (
        dev,
        ExplorerTab.actions,
        'export',
      ),
    );
    expect(find.text('Result · Export'), findsOneWidget);
    expect(find.text('Save as…'), findsOneWidget);

    // An action of a point: its device is on screen with the point in the
    // inspector, and the answer is the point's, not the device's.
    const temp = '$dev/temp';
    app.api
      ..metas[temp] = NodeMeta(
        ty: TypeCode.number,
        actions: {'export': ActionMeta(level: Perm.config)},
      )
      ..invokes['$temp ▸ export'] = [
        Value.from({'name': 'temp'}),
      ];
    app.store.dispatchSync(
      AddNodesAction(
        [
          const NodeInfo(key: dev, name: 'plc1', hasChildren: true),
          const NodeInfo(key: temp, name: 'temp', type: TypeCode.number),
        ].lock,
      ),
    );
    app.store
      ..dispatchSync(StageInvokeAction(temp, 'export', const {}))
      ..dispatchSync(SetOpenAction(true));
    await app.settle(t);
    await t.tap(find.text('Apply 1 change'));
    await app.settle(t);
    await t.tap(find.descendant(of: panel, matching: find.text('Show')));
    await app.settle(t);
    final p = app.store.state.nodes;
    expect((p.selectedNode, p.point, p.action), (dev, temp, 'export'));
    expect(find.text('Result · Export'), findsOneWidget);
    expect(find.text('temp'), findsWidgets);
    expect(find.text('wyrm-driver-branch/1'), findsNothing);
  });
}
