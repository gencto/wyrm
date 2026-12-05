import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/historian/actions/follow_history_action.dart';
import 'package:business/redux/historian/actions/pick_point_action.dart';
import 'package:business/redux/historian/actions/set_selected_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/site/actions/view_site_action.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// One intent, one state (studio-rules §9, rule `action-states`): an
/// action whose steps followed its own state in `after()` (the history's
/// subscriptions, a site switch's watches) told the screen once for its
/// state and once per step. Now the steps run with `notify: false` inside
/// `reduce` and the screen is told once, when the action ends.
void main() {
  late FakeWyrmApi api;
  late Store<AppState> s;

  const base = 'wy/central/sys/history';
  const a = 'wy/central/downstream/m/a';
  const b = 'wy/central/downstream/m/b';

  Child node(String name, {String? display}) =>
      Child(name, NodeMeta(display: display));

  setUp(() async {
    final login = FakeLogin();
    api = login.session.api;
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
    api.children_['$base/vav'] = [node('w9', display: a)];
    // History on screen: its group and points are followed live.
    s.dispatchSync(FollowHistoryAction(show: true));
    await pumpEventQueue();
    api.lists[base]!.add(ListRefreshed([node('ahu'), node('vav')]));
    await pumpEventQueue();
    api.lists['$base/ahu']!.add(
      ListRefreshed([node('w0', display: a), node('w1', display: b)]),
    );
    await pumpEventQueue();
  });

  /// The states the screen was told of while [act] ran, up to the one it
  /// left in the store; what the broker answers later is not counted.
  Future<int> told(void Function() act) async {
    await pumpEventQueue();
    final seen = <AppState>[];
    final sub = s.onChange.listen(seen.add);
    act();
    final done = s.state;
    await pumpEventQueue();
    await sub.cancel();
    return seen.takeWhile((x) => !identical(x, done)).length + 1;
  }

  test('a point picked: the points and their subscriptions', () async {
    expect(await told(() => s.dispatchSync(PickPointAction(a))), 1);
    expect(s.state.historian.points, [a]);
    expect(s.state.historian.follow!.values, contains(a));
  });

  test('another group: the group and its list', () async {
    expect(await told(() => s.dispatchSync(SetSelectedAction('vav'))), 1);
    expect(s.state.historian.selected, 'vav');
    expect(s.state.historian.follow!.lists, contains('$base/vav'));
  });

  test("a site switch: the new site's state and every step after", () async {
    expect(await told(() => s.dispatchSync(ViewSiteAction('edge'))), 1);
    expect(SelectSite(s.state).viewed, 'edge');
    expect(
      s.state.historian.follow!.lists,
      contains('wy/edge/sys/history'),
    );
  });
}
