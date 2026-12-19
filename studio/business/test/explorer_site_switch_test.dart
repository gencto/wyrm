import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/nodes/actions/rewatch_explorer_action.dart';
import 'package:business/redux/nodes/actions/set_selected_node_action.dart';
import 'package:business/redux/nodes/actions/show_explorer_action.dart';
import 'package:business/redux/site/actions/switch_site_action.dart';
import 'package:flutter_test/flutter_test.dart';

import 'support/fake_wyrm.dart';

/// Explorer stays shown while the site switcher moves to another broker:
/// a node picked there has its values watched (owner report 2026-12-19,
/// edge via operion: every point read "no value").
void main() {
  late Store<AppState> s;

  setUp(() async {
    final login = FakeLogin();
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
  });

  test('a node picked after a site switch has its values watched', () async {
    await s.dispatchAndWait(ShowExplorerAction());
    await s.dispatchAndWait(SwitchSiteAction('edge'));
    await Future<void>.delayed(const Duration(milliseconds: 20));

    const dev = 'wy/edge/downstream/modbus/rs485_1/u2';
    s
      ..dispatchSync(SetSelectedNodeAction(dev))
      // the page's connector does this when its keys change
      ..dispatchSync(RewatchExplorerAction());

    expect(depsOf(s).liveValues.watched, contains('$dev/*'));
    expect(s.state.live.watched.keys, contains('$dev/*'));
  });
}
