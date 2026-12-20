import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/nodes/actions/open_point_history_action.dart';
import 'package:business/redux/nodes/actions/select_node_action.dart';
import 'package:business/redux/nodes/actions/set_children_action.dart';
import 'package:business/redux/nodes/actions/set_point_filter_action.dart';
import 'package:business/wyrm/explorer.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/explorer_tab.dart';
import 'package:models/node_detail.dart';
import 'package:models/node_info.dart';
import 'package:models/watch_group.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

const dev = 'wy/central/downstream/modbus/line1/ahu1';

/// The watch groups History read, as its list leaves them in the state.
class _Groups extends ReduxAction<AppState> {
  _Groups(this.keys);

  final List<String> keys;

  @override
  AppState reduce() => state.copyWith.historian(
    groups: [
      WatchGroup(
        name: 'linker',
        watchIds: [for (var i = 0; i < keys.length; i++) 'w$i'].lock,
        keys: keys.lock,
      ),
    ].lock,
  );
}

/// A point's full meta, read quietly when its device is selected.
class _Detail extends ReduxAction<AppState> {
  _Detail(this.key, {required this.hasHistory});

  final String key;
  final bool hasHistory;

  @override
  AppState reduce() => state.copyWith.nodes(
    detail: state.nodes.detail.add(
      key,
      NodeDetail(key: key, hasHistory: hasHistory),
    ),
  );
}

/// The History tab's list of a node's recorded values and the trend icon
/// of the Points tab (owner request 2026-12-19): where "recorded" comes
/// from, and the one intent that opens a point's history.
void main() {
  late FakeWyrmApi api;
  late Store<AppState> s;

  /// An admin by default (reaches `sys`); with [grants], a role that does
  /// not.
  Future<void> logIn({List<(String, String)>? grants}) async {
    final login = FakeLogin(
      session: grants == null
          ? null
          : FakeSession(
              who: identityOf(
                subject: 'user:olena',
                site: 'central',
                roles: const ['operator'],
                max: 'write',
                grants: grants,
              ),
            ),
    );
    api = login.session.api;
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction(grants == null ? 'admin' : 'olena'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
  }

  NodeInfo point(String name, {bool history = false}) => NodeInfo(
    key: '$dev/$name',
    name: name,
    type: TypeCode.number,
    unit: '°C',
    hasHistory: history,
  );

  Future<void> showDevice(List<NodeInfo> points) async {
    s.dispatchSync(SetChildrenAction(dev, points.lock));
    await s.dispatchAndWait(SelectNodeAction(dev));
  }

  List<String> recorded() => [
    for (final r in ExplorerView(s.state).recordedRows) r.id,
  ];

  group('recorded points', () {
    test('the list row overlay has_history tells it (no sys right '
        'needed)', () async {
      await logIn(grants: const [('wy/central/downstream/**', 'write')]);
      await showDevice([
        point('temp', history: true),
        point('flow'),
        point('rh', history: true),
      ]);

      expect(recorded(), ['$dev/temp', '$dev/rh']);
      final rows = ExplorerView(s.state).pointRows;
      expect(
        {for (final r in rows) r.id.split('/').last: r.recorded},
        {'temp': true, 'flow': false, 'rh': true},
      );
    });

    test('the full meta (attr.history) tells it when the list row does '
        'not', () async {
      await logIn(grants: const [('wy/central/downstream/**', 'write')]);
      await showDevice([point('temp'), point('flow')]);
      s.dispatchSync(_Detail('$dev/flow', hasHistory: true));

      expect(recorded(), ['$dev/flow']);
    });

    test('with no overlay, the watch groups tell it to a role that reaches '
        'sys', () async {
      await logIn();
      await showDevice([point('temp'), point('flow')]);
      expect(recorded(), isEmpty);

      s.dispatchSync(_Groups(['$dev/flow', 'wy/central/downstream/x/y']));

      expect(recorded(), ['$dev/flow']);
      expect(ExplorerView(s.state).recordedOf('$dev/temp'), isFalse);
    });

    test('the watch groups are not read for a role without sys', () async {
      await logIn(grants: const [('wy/central/downstream/**', 'write')]);
      await showDevice([point('temp'), point('flow')]);
      // groups a former session left, or a test's: not this role's to read
      s.dispatchSync(_Groups(['$dev/flow']));

      expect(recorded(), isEmpty);
      expect(ExplorerView(s.state).addsWatches, isFalse);
    });

    test('an admin may add a watch: the empty state says where', () async {
      await logIn();
      expect(ExplorerView(s.state).addsWatches, isTrue);
    });

    test('the list ignores the Points filter and keeps a recorded '
        'diagnostic', () async {
      await logIn(grants: const [('wy/central/downstream/**', 'write')]);
      await showDevice([
        point('temp', history: true),
        point('rh', history: true),
        point('requests', history: true),
      ]);
      s.dispatchSync(SetPointFilterAction('temp'));

      expect(recorded(), ['$dev/temp', '$dev/rh', '$dev/requests']);
      expect(
        [for (final r in ExplorerView(s.state).pointRows) r.id],
        [
          '$dev/temp',
        ],
      );
    });

    test('nothing selected: no rows', () async {
      await logIn();
      expect(recorded(), isEmpty);
    });
  });

  group('OpenPointHistoryAction', () {
    test('shows the point and the History tab in one state, then reads its '
        'history and its meta', () async {
      await logIn(grants: const [('wy/central/downstream/**', 'write')]);
      await showDevice([point('temp', history: true), point('flow')]);
      expect(s.state.nodes.tab, isNot(ExplorerTab.history));
      api.calls.clear();

      final states = <AppState>[];
      final sub = s.onChange.listen(states.add);
      final gate = api.hold('$dev/temp ▸ history');
      final done = s.dispatchAndWait(OpenPointHistoryAction('$dev/temp'));
      await Future<void>.delayed(Duration.zero);

      // the first state shown holds both: no point on the old tab between
      // (the reads then tell their own steps)
      expect(states, isNotEmpty);
      expect(states.first.nodes.point, '$dev/temp');
      expect(states.first.nodes.tab, ExplorerTab.history);

      gate.complete();
      await done;
      await sub.cancel();

      expect(api.calls.where((c) => c.op == 'history').map((c) => c.key), [
        '$dev/temp',
      ]);
      expect(api.calls.where((c) => c.op == 'meta').map((c) => c.key), [
        '$dev/temp',
      ]);
      expect(s.state.nodes.selectedNode, dev, reason: 'the device stays');
    });

    test('a meta already read is not read again', () async {
      await logIn(grants: const [('wy/central/downstream/**', 'write')]);
      await showDevice([point('temp', history: true)]);
      s.dispatchSync(_Detail('$dev/temp', hasHistory: true));
      api.calls.clear();

      await s.dispatchAndWait(OpenPointHistoryAction('$dev/temp'));

      expect(api.calls.where((c) => c.op == 'meta'), isEmpty);
      expect(api.calls.where((c) => c.op == 'history'), hasLength(1));
    });

    test('the history on screen already: nothing changes', () async {
      await logIn(grants: const [('wy/central/downstream/**', 'write')]);
      await showDevice([point('temp', history: true)]);
      await s.dispatchAndWait(OpenPointHistoryAction('$dev/temp'));
      api.calls.clear();
      final before = s.state;

      await s.dispatchAndWait(OpenPointHistoryAction('$dev/temp'));

      expect(identical(s.state, before), isTrue);
      expect(api.calls, isEmpty);
    });
  });
}
