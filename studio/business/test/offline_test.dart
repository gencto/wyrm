import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/live/actions/read_failed_action.dart';
import 'package:business/redux/live/actions/set_live_values_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/nodes/actions/list_failed_action.dart';
import 'package:business/redux/nodes/actions/set_children_action.dart';
import 'package:business/redux/peers/actions/retrieve_peers_action.dart';
import 'package:business/redux/site/actions/follow_sites_action.dart';
import 'package:business/redux/site/actions/set_connected_action.dart';
import 'package:business/redux/site/actions/switch_site_action.dart';
import 'package:business/wyrm/explorer.dart';
import 'package:business/wyrm/freshness.dart';
import 'package:business/wyrm/shell.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/freshness.dart';
import 'package:models/link_info.dart';
import 'package:models/link_state.dart';
import 'package:models/live_value.dart';
import 'package:models/node_info.dart';
import 'package:models/plain_value.dart';
import 'package:models/site_reach.dart';
import 'package:models/stale_reason.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

class _Read with Selectors, NothingInFlight {
  _Read(this.state);

  @override
  final AppState state;
}

/// What Studio shows while a broker does not answer
/// (docs/design/specs/offline.md): case A, the gateway socket is lost;
/// case B, the gateway answers and the site on screen does not. What was
/// shown stays, marked stale with its age; a state read from it is not
/// told as the state now; it is live again once the broker answers.
void main() {
  late FakeLogin login;
  late FakeWyrmApi api;
  late Store<AppState> s;

  const down = 'wy/central/downstream';
  const point = 'wy/edge/downstream/m/a';
  final lost = WyrmException(StatusCode.of(Status.timeout), 'timeout');

  setUp(() async {
    login = FakeLogin();
    api = login.session.api;
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
  });

  Future<void> settle([int ms = 0]) =>
      Future<void>.delayed(Duration(milliseconds: ms));
  Future<void> batch() => settle(260);
  int now() => DateTime.now().toUtc().microsecondsSinceEpoch;
  int calls(String op, String key) =>
      api.calls.where((c) => c.op == op && c.key == key).length;

  Child broker(String site) => Child(
    site,
    NodeMeta(is_: const TText('wy:broker'), attr: {'site': VStr(site)}),
  );

  void connected(String node, bool v) => api.subs['$down/*/connected']!.add(
    ValSample('$down/$node/connected', Sample(VBool(v), t: now())),
  );

  /// The switcher follows `edge` below `central`, which answers.
  Future<void> followEdge() async {
    api.children_[down] = [broker('edge')];
    await s.dispatchAndWait(FollowSitesAction(show: true));
    connected('edge', true);
    await batch();
  }

  LiveValue sample(num v, DateTime t) =>
      LiveValue(time: t, value: PlainValue.number(v));

  group('case A: the gateway socket is lost', () {
    test('everything held is stale since the loss, the sites below are not '
        'known (not away); the socket back makes it live', () async {
      await followEdge();
      expect(siteFreshnessOf(s.state, 'central'), Freshness.live);
      expect(siteReachOf(s.state, 'edge'), SiteReach.reached);

      s.dispatchSync(SetConnectedAction(false));
      final site = SelectSite(s.state);
      expect(site.lostAt, isNotNull);
      expect(siteFreshnessOf(s.state, 'central'), Freshness.stale);
      expect(staleSinceOf(s.state, 'central'), site.lostAt);
      // a site below is not told away for a socket Studio lost itself
      expect(siteReachOf(s.state, 'edge'), SiteReach.unknown);
      expect(awaySitesOf(s.state), isEmpty);
      // the banner says the gateway is lost, not that a site is away
      expect(site.viewedStale, StaleReason.lost);
      expect(site.staleNote?.reason, StaleReason.lost);
      expect(site.viewedAnswers, isFalse);

      s.dispatchSync(SetConnectedAction(true));
      expect(SelectSite(s.state).lostAt, isNull);
      expect(siteFreshnessOf(s.state, 'central'), Freshness.live);
      expect(SelectSite(s.state).viewedAnswers, isTrue);
      expect(SelectSite(s.state).staleNote, isNull);
    });

    test('a link state read before the loss is not the state now', () {
      const info = LinkInfo(id: 'mock', state: LinkState.connected);
      expect(_Read(s.state).stateOfLink(info), LinkState.connected);
      s.dispatchSync(SetConnectedAction(false));
      expect(_Read(s.state).stateOfLink(info), isNull);
      s.dispatchSync(SetConnectedAction(true));
      expect(_Read(s.state).stateOfLink(info), LinkState.connected);
    });
  });

  group('case B: the gateway answers, the site on screen does not', () {
    test('a read that loses its broker keeps the value, stale with its '
        'age; a sample of that site makes it live again', () async {
      await followEdge();
      await s.dispatchAndWait(SwitchSiteAction('edge'));
      await settle(20);
      final t = DateTime.now().toUtc().subtract(const Duration(minutes: 3));
      s.dispatchSync(SetLiveValuesAction({point: sample(7, t)}));
      expect(freshnessOfKey(s.state, point), Freshness.live);

      s.dispatchSync(ReadFailedAction(point, lost));
      // the value stays, not marked failed
      expect(s.state.live.values[point]?.value, const PlainValue.number(7));
      expect(s.state.live.failed.containsKey(point), isFalse);
      expect(siteReachOf(s.state, 'edge'), SiteReach.away);
      expect(awaySitesOf(s.state), {'edge'});
      expect(freshnessOfKey(s.state, point), Freshness.stale);
      final site = SelectSite(s.state);
      expect(site.viewedStale, StaleReason.away);
      expect(site.viewedStaleSince, isNotNull);
      expect(site.staleNote?.since, site.viewedStaleSince);
      expect(site.viewedAnswers, isFalse);

      s.dispatchSync(SetLiveValuesAction({point: sample(8, DateTime.now())}));
      expect(siteReachOf(s.state, 'edge'), SiteReach.reached);
      expect(freshnessOfKey(s.state, point), Freshness.live);
      expect(SelectSite(s.state).viewedStale, isNull);
    });

    test('the home site is never told away by a read of its own', () async {
      await followEdge();
      const own = 'wy/central/downstream/m/a';
      s
        ..dispatchSync(SetLiveValuesAction({own: sample(1, DateTime.now())}))
        ..dispatchSync(ReadFailedAction(own, lost));
      expect(siteReachOf(s.state, 'central'), SiteReach.reached);
      expect(SelectSite(s.state).unreached, isEmpty);
      // its read failed as before: a read of the home site lost is the
      // key's own failure, not a site away
      expect(s.state.live.failed.containsKey(own), isTrue);
    });

    test('a list that loses its broker keeps its rows', () async {
      await followEdge();
      await s.dispatchAndWait(SwitchSiteAction('edge'));
      await settle(20);
      const parent = 'wy/edge/downstream/m';
      s
        ..dispatchSync(
          SetChildrenAction(
            parent,
            const IListConst([NodeInfo(key: '$parent/a', name: 'a')]),
          ),
        )
        ..dispatchSync(ListFailedAction(parent, lost));
      expect(
        ExplorerView(s.state).childrenOf(parent).map((n) => n.name),
        ['a'],
      );
      expect(siteReachOf(s.state, 'edge'), SiteReach.away);

      // a list of a site that answers and refuses is emptied as before
      s.dispatchSync(
        ListFailedAction(
          parent,
          WyrmException(StatusCode.of(Status.notFound), 'gone'),
        ),
      );
      expect(ExplorerView(s.state).childrenOf(parent), isEmpty);
    });

    test('the Sites map keeps what it drew when its broker is lost', () async {
      await followEdge();
      await s.dispatchAndWait(SwitchSiteAction('edge'));
      await settle(20);
      api.children_['wy/edge/downstream'] = [broker('plant')];
      await s.dispatchAndWait(RetrievePeersAction());
      List<String> drawn() => [
        for (final p in s.state.peers.table.values) p.site,
      ];
      final before = drawn();
      expect(before, contains('plant'));

      api.errors
        ..['wy/edge/sys/upstream'] = lost
        ..['wy/edge/downstream'] = lost;
      await s.dispatchAndWait(RetrievePeersAction());
      expect(drawn(), before);
      expect(siteReachOf(s.state, 'edge'), SiteReach.away);
      expect(SelectSite(s.state).viewedStale, StaleReason.away);
    });

    test('its broker says it is gone, then back: the switcher marks it and '
        'what is shown is read again', () async {
      await followEdge();
      await s.dispatchAndWait(SwitchSiteAction('edge'));
      await settle(20);
      connected('edge', false);
      await batch();
      expect(siteReachOf(s.state, 'edge'), SiteReach.away);
      expect(SelectSite(s.state).viewedStale, StaleReason.away);
      final reads = calls('children', down);

      connected('edge', true);
      await batch();
      expect(siteReachOf(s.state, 'edge'), SiteReach.reached);
      expect(SelectSite(s.state).viewedStale, isNull);
      // the switcher's sites are read again once the site answers
      expect(calls('children', down), greaterThan(reads));
    });
  });
}
