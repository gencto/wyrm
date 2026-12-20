// The fake streams live as long as each test.

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/links/actions/retrieve_links_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/peers/actions/retrieve_peers_action.dart';
import 'package:business/wyrm/sites.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/catalog_category.dart';
import 'package:models/link_category.dart';
import 'package:models/link_state.dart';
import 'package:models/live_value.dart';
import 'package:models/plain_value.dart';
import 'package:models/site_node.dart';
import 'package:models/site_pick.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// Sets the state as [change] makes it.
class _Set extends Action {
  _Set(this.change);

  final AppState Function(AppState state) change;

  @override
  AppState reduce() => change(state);
}

void main() {
  late FakeLogin login;
  late FakeWyrmApi api;
  late Store<AppState> s;

  setUp(() async {
    login = FakeLogin();
    api = login.session.api;
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
  });

  void broker({bool outputs = true}) {
    api.children_['wy/central/sys/upstream'] = [Child('ops', NodeMeta())];
    api.children_['wy/central/downstream'] = [
      Child(
        'edge',
        NodeMeta(
          is_: const TText('wy:broker'),
          attr: {'site': const VStr('edge')},
        ),
      ),
      Child('uns', NodeMeta(is_: const TText('wy:link'))),
      Child('mock', NodeMeta(is_: const TText('wy:link'))),
    ];
    api.initial['wy/central/sys/upstream/*/*'] = [
      const ValSample(
        'wy/central/sys/upstream/ops/url',
        Sample(VStr('quic/ops:7449'), t: 1),
      ),
    ];
    api.initial['wy/central/sys/upstream_connected'] = [
      const ValSample(
        'wy/central/sys/upstream_connected',
        Sample(VInt(1), t: 1),
      ),
    ];
    if (outputs) {
      api.metas['wy/central/sys/upstream'] = NodeMeta(
        attr: {
          'outputs': Value.from([
            {
              'link': 'uns',
              'driver': 'uplink-mqtt',
              'builtin': false,
              'title': 'MQTT (UNS)',
              'category': 'Platforms',
              'direction': 'out',
            },
            {
              'link': 'pg',
              'driver': 'pkg:postgres',
              'title': 'PostgreSQL',
              'category': 'History sync',
              'direction': 'out',
            },
          ]),
        },
      );
    }
  }

  test('RetrievePeersAction: upstreams with values, brokers below, and the '
      'outputs of attr.outputs (ADR 0056), one per row (ADR 0074)', () async {
    broker();
    await s.dispatchAndWait(RetrievePeersAction());

    final byKind = {
      for (final p in s.state.peers.table.values) '${p.kind.name}:${p.site}': p,
    };
    expect(byKind.keys, unorderedEquals(['upstream:ops', 'downstream:edge']));
    expect(byKind['upstream:ops']!.url, 'quic/ops:7449');
    expect(byKind['upstream:ops']!.connected, isTrue);
    expect(
      [for (final o in s.state.peers.outputs!) o.path],
      ['uns', 'pg'],
      reason: 'a platform link is an ordinary output: one card per link',
    );
    expect(s.state.peers.outputs!.first.row.driver, 'uplink-mqtt');
  });

  test('a broker before ADR 0056 names no outputs: none, no platform card '
      'of its own', () async {
    broker(outputs: false);
    await s.dispatchAndWait(RetrievePeersAction());
    expect(s.state.peers.outputs, isNull);
    expect(
      siteMapOf(s.state).where((n) => n.pick.node == SiteNode.output),
      isEmpty,
    );
  });

  test('a row of a broker before ADR 0074 (the built-in `uplink`) is one '
      'ordinary card: its mark is not read', () async {
    broker();
    api.metas['wy/central/sys/upstream'] = NodeMeta(
      attr: {
        'outputs': Value.from([
          {'link': 'uplink', 'builtin': true, 'direction': 'out'},
        ]),
      },
    );
    await s.dispatchAndWait(RetrievePeersAction());
    expect([for (final o in s.state.peers.outputs!) o.path], ['uplink']);
  });

  test('the map draws each output above this broker with what it shows, '
      'read live; the inspector says it all', () async {
    broker();
    api.children_['wy/central/sys/links'] = [Child('pg', NodeMeta())];
    api.metas['wy/central/sys/links/pg'] = NodeMeta(
      attr: {'driver': const VStr('pkg:postgres')},
    );
    await s.dispatchAndWait(RetrieveLinksAction());
    await s.dispatchAndWait(RetrievePeersAction());
    final at = DateTime.utc(2026, 12, 4);
    LiveValue v(PlainValue p) => LiveValue(time: at, value: p);
    s.dispatchSync(
      _Set(
        (st) => st.copyWith.live(
          values: {
            'wy/central/sys/links/pg/state': v(const PlainValue.text('failed')),
            'wy/central/downstream/pg/last_sent': v(
              const PlainValue.text('2026-12-04T03:30:43Z'),
            ),
            'wy/central/downstream/pg/backlog': v(const PlainValue.number(42)),
            'wy/central/downstream/pg/error': v(
              const PlainValue.text('connection refused'),
            ),
            'wy/central/downstream/uns/status': v(
              const PlainValue.text('connected'),
            ),
          }.lock,
        ),
      ),
    );

    final map = siteMapOf(s.state);
    final outputs = [
      for (final n in map)
        if (n.pick.node == SiteNode.output) n,
    ];
    expect([for (final n in outputs) n.name], ['uns', 'pg']);
    final self = map.firstWhere((n) => n.pick.node == SiteNode.self).pick;
    expect(outputs.every((n) => n.parent == self), isTrue);
    final pg = outputs.last;
    expect(pg.offline, isTrue, reason: 'its link failed');
    expect(pg.output!.linkState, LinkState.failed);
    expect(pg.output!.lastSent, DateTime.utc(2026, 12, 4, 3, 30, 43));
    expect(pg.output!.backlog, 42);
    expect(
      pg.output!.category,
      const CatalogCategory.known(LinkCategory.historySync),
    );
    final uns = outputs.first;
    expect(uns.offline, isFalse, reason: 'its link did not fail');
    expect(uns.output!.status, 'connected');
    expect(uns.output!.readsByGrant, isTrue);
    expect(uns.output!.title, 'MQTT (UNS)');
    expect(pg.output!.readsByGrant, isFalse);

    s.dispatchSync(
      _Set(
        (st) => st.copyWith.peers(
          selectedPeer: const SitePick(SiteNode.output, 'pg'),
        ),
      ),
    );
    final d = siteDetailOf(s.state)! as OutputDetail;
    expect(d.key, 'wy/central/downstream/pg');
    expect(d.facts.error, 'connection refused');
    expect(
      sitesKeysOf(s.state),
      containsAll([
        'wy/central/sys/links/*/state',
        'wy/central/downstream/*/last_sent',
        'wy/central/downstream/pg/*/status',
        'wy/central/downstream/pg/*/error',
      ]),
      reason: 'the leaves of the upstreams of the output picked alone',
    );
    expect(
      sitesKeysOf(s.state).where((k) => k.contains('/uplink/')),
      isEmpty,
      reason: 'no pattern of a built-in uplink is left',
    );
  });

  test('a two-way output (a file store) says nothing of sends: only an '
      'out link shows last_sent and backlog (ADR 0056 §4)', () async {
    broker();
    api.metas['wy/central/sys/upstream'] = NodeMeta(
      attr: {
        'outputs': Value.from([
          {
            'link': 'files',
            'driver': 's3',
            'title': 'S3',
            'category': 'File stores',
            'direction': 'both',
          },
          {
            'link': 'pg',
            'driver': 'pkg:postgres',
            'title': 'PostgreSQL',
            'category': 'History sync',
            'direction': 'out',
          },
        ]),
      },
    );
    await s.dispatchAndWait(RetrievePeersAction());
    final facts = {
      for (final n in siteMapOf(s.state))
        if (n.output case final f?) n.name: f.reportsSends,
    };
    expect(facts, {'files': false, 'pg': true});
  });
}
