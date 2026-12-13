// The fake streams live as long as each test.

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/link_install/actions/retrieve_install_catalog_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/site/actions/retrieve_sites_action.dart';
import 'package:business/wyrm/catalog.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/config_closed.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// Add a link offers the brokers below the site logged into, and says which
/// of them a config call cannot reach: a broker on the way whose
/// `sys/upstream/<the one above>/allow_config` is off drops it (ADR 0018),
/// which ended as `timeout: no reply` (owner report 2026-12-10).
void main() {
  late FakeWyrmApi api;
  late Store<AppState> s;

  setUp(() async {
    final login = FakeLogin();
    api = login.session.api;
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
  });

  Child broker(String site) => Child(
    site,
    NodeMeta(is_: const TText('wy:broker'), attr: {'site': VStr(site)}),
  );
  void value(String key, Value v) =>
      api.initial[key] = [ValSample(key, Sample(v, t: 1))];

  /// central ▸ edge ▸ plant, with the `allow_config` of each hop.
  Future<void> chain({required bool edge, required bool plant}) async {
    api
      ..children_['wy/central/downstream'] = [broker('edge')]
      ..children_['wy/edge/downstream'] = [broker('plant')]
      ..children_['wy/plant/downstream'] = []
      ..metas['wy/central/sys/links'] = NodeMeta();
    for (final site in ['central', 'edge', 'plant']) {
      value('wy/$site/sys/distribution', const VStr('linux-aarch64'));
    }
    value('wy/central/sys/version', const VStr('0.3.0'));
    value('wy/edge/sys/upstream/central/allow_config', VBool(edge));
    value('wy/plant/sys/upstream/edge/allow_config', VBool(plant));
    await s.dispatchAndWait(RetrieveSitesAction());
    await s.dispatchAndWait(RetrieveInstallCatalogAction());
  }

  Map<String, ConfigClosed?> closed() => {
    for (final t in s.state.linkInstall.targets) t.site: t.closed,
  };

  test('every hop allows config: every broker is offered', () async {
    await chain(edge: true, plant: true);
    expect(closed(), {'central': null, 'edge': null, 'plant': null});
    expect(_Sel(s.state).installTargetReason('plant'), isNull);
  });

  test('a broker that takes no config from above is marked, with the one '
      'above it', () async {
    await chain(edge: true, plant: false);
    expect(closed(), {
      'central': null,
      'edge': null,
      'plant': const ConfigClosed(site: 'plant', upstream: 'edge'),
    });
    expect(
      _Sel(s.state).installTargetReason('plant'),
      const InstallClosed(ConfigClosed(site: 'plant', upstream: 'edge')),
    );
  });

  test('a closed hop on the way closes what is below it too', () async {
    await chain(edge: false, plant: true);
    const atEdge = ConfigClosed(site: 'edge', upstream: 'central');
    expect(closed(), {'central': null, 'edge': atEdge, 'plant': atEdge});
    // each hop is read once
    expect(
      api.calls
          .where(
            (c) =>
                c.op == 'subscribe' &&
                c.key == 'wy/edge/sys/upstream/central/allow_config',
          )
          .length,
      1,
    );
  });
}

/// The selectors over a state.
class _Sel with Selectors, NothingInFlight {
  _Sel(this.state);

  @override
  final AppState state;
}
