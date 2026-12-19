// The fake streams live as long as each test.

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/links/actions/grant_link_action.dart';
import 'package:business/redux/live/actions/set_live_values_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/peers/actions/hide_sites_action.dart';
import 'package:business/redux/peers/actions/pick_site_node_action.dart';
import 'package:business/redux/peers/actions/retrieve_output_tree_action.dart';
import 'package:business/redux/peers/actions/show_sites_action.dart';
import 'package:business/redux/site/actions/set_connected_action.dart';
import 'package:business/wyrm/catalog.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:business/wyrm/decode/link_grants.dart';
import 'package:business/wyrm/sites.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:logging/logging.dart';
import 'package:models/catalog_category.dart';
import 'package:models/grant.dart';
import 'package:models/known_link.dart';
import 'package:models/link_category.dart';
import 'package:models/live_value.dart';
import 'package:models/plain_value.dart';
import 'package:models/site_node.dart';
import 'package:models/site_pick.dart';
import 'package:models/upstream_state.dart';
import 'package:wyrm_client/wyrm_client.dart' hide Grant;

import 'support/fake_wyrm.dart';

const _root = 'wy/central';
const _mq = SitePick(SiteNode.output, 'mq');
const _pg = SitePick(SiteNode.output, 'pg');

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
    api.children_['$_root/sys/upstream'] = [];
    api.children_['$_root/downstream'] = [
      Child('mq', NodeMeta(is_: const TText('wy:link'))),
      Child('pg', NodeMeta(is_: const TText('wy:link'))),
    ];
    api.metas['$_root/sys/upstream'] = NodeMeta(
      attr: {
        'outputs': Value.from([
          {
            'link': 'mq',
            'driver': 'pkg:uplink-homeassistant',
            'title': 'Home Assistant',
            'category': 'Platforms',
            'direction': 'out',
          },
          {'link': 'pg', 'driver': 'pkg:postgres', 'direction': 'out'},
        ]),
      },
    );
    // the tree of a platform link (ADR 0074)
    api.metas['$_root/downstream/mq'] = NodeMeta(
      actions: {
        'add_upstream': ActionMeta(
          level: Perm.config,
          display: 'Add Home Assistant upstream',
          params: {'name': ParamMeta(), 'url': ParamMeta()},
        ),
      },
    );
    api.children_['$_root/downstream/mq'] = [
      Child('status', NodeMeta(ty: TypeCode.string)),
      // a folder of the link's own names no platform: no upstream
      Child('stats', NodeMeta()),
      Child('home', NodeMeta()),
    ];
    api.metas['$_root/downstream/mq/stats'] = NodeMeta();
    api.metas['$_root/downstream/mq/home'] = NodeMeta(
      attr: {'kind': const VStr('homeassistant')},
      actions: {
        'edit': ActionMeta(level: Perm.config, params: {'url': ParamMeta()}),
        'remove': ActionMeta(level: Perm.config),
        'set_password': ActionMeta(
          level: Perm.config,
          display: 'Set password',
          params: {'password': ParamMeta(editor: 'password')},
        ),
        'test_connection': ActionMeta(
          level: Perm.config,
          result: const ResultType(TypeCode.map),
        ),
      },
    );
    api.metas['$_root/sys/links/mq'] = NodeMeta();
    api.metas['$_root/downstream/pg'] = NodeMeta();
    api.metas['$_root/sys/links/pg'] = NodeMeta();
  });

  List<String> warnings() {
    final seen = <String>[];
    final sub = decodeLog.onRecord.listen((r) => seen.add(r.message));
    addTearDown(sub.cancel);
    Logger.root.level = Level.ALL;
    return seen;
  }

  OutputFacts picked() => (siteDetailOf(s.state)! as OutputDetail).facts;

  test('a platform link picked: its upstreams by the tree, with the actions '
      'their nodes offer and their own live words; no grant = it reads '
      'nothing', () async {
    await s.dispatchAndWait(ShowSitesAction());
    await s.dispatchAndWait(PickSiteNodeAction(_mq));

    final f = picked();
    expect(f.readsByGrant, isTrue);
    expect(f.commandsByGrant, isTrue, reason: 'Home Assistant sets points');
    expect(f.readsNothing, isTrue, reason: 'its grants were read: none');
    final tree = f.tree!;
    expect(tree.add!.name, 'add_upstream');
    expect(tree.add!.display, 'Add Home Assistant upstream');
    expect([for (final u in tree.upstreams) u.name], ['home']);
    final home = tree.upstreams.single;
    expect(
      {for (final a in home.actions) a.name: (a.asks, a.answers)},
      {
        'edit': (true, false),
        'remove': (false, false),
        'set_password': (true, false),
        'test_connection': (false, true),
      },
    );
    expect(home.status, isNull, reason: 'not arrived yet');

    // its leaves are watched while it is picked, and read from the cache
    expect(
      s.state.peers.watching,
      containsAll([
        '$_root/downstream/mq/*/status',
        '$_root/downstream/mq/*/error',
      ]),
    );
    api.subs['$_root/downstream/mq/*/status']!.add(
      const ValSample(
        '$_root/downstream/mq/home/status',
        Sample(VStr('failed'), t: 1),
      ),
    );
    api.subs['$_root/downstream/mq/*/error']!.add(
      const ValSample(
        '$_root/downstream/mq/home/error',
        Sample(VStr('bad user name or password'), t: 1),
      ),
    );
    // live values arrive in batches of 200 ms
    await Future<void>.delayed(const Duration(milliseconds: 260));
    final live = picked().tree!.upstreams.single;
    expect(live.state, UpstreamState.failed);
    expect(live.error, 'bad user name or password');
    expect(siteDetailOf(s.state).offered('home', 'remove')!.asks, isFalse);
    expect(siteDetailOf(s.state).offered('home', 'none'), isNull);
  });

  test('an output says its own status while its site is live; once the '
      'gateway is lost the word goes, the count it waits stays', () async {
    await s.dispatchAndWait(ShowSitesAction());
    s.dispatchSync(
      SetLiveValuesAction({
        '$_root/downstream/pg/status': LiveValue(
          value: const PlainValue.text('connected'),
          time: DateTime.utc(2026, 12, 19),
        ),
        '$_root/downstream/pg/backlog': LiveValue(
          value: const PlainValue.number(120),
          time: DateTime.utc(2026, 12, 19),
        ),
      }),
    );
    OutputFacts pg() => siteMapOf(
      s.state,
    ).firstWhere((n) => n.pick == _pg).output!;
    expect(pg().status, 'connected');
    expect(pg().backlog, 120);

    s.dispatchSync(SetConnectedAction(false));
    expect(pg().status, isNull, reason: 'a held word says nothing of now');
    expect(pg().backlog, 120);
    expect(siteMapOf(s.state).firstWhere((n) => n.pick == _pg).offline, isTrue);
  });

  test('the grants of the link (sys/links/<id> attr.grants) decide whether '
      'it reads; a grant given from Sites reads the tree again', () async {
    await s.dispatchAndWait(ShowSitesAction());
    await s.dispatchAndWait(PickSiteNodeAction(_mq));
    expect(picked().readsNothing, isTrue);

    api.invokes['$_root/sys/links/mq ▸ grant'] = [];
    api.metas['$_root/sys/links/mq'] = NodeMeta(
      attr: {
        'grants': Value.from([
          {'path': 'wy/{site}/downstream', 'level': 'read'},
        ]),
      },
    );
    await s.dispatchAndWait(
      GrantLinkAction(
        'mq',
        path: 'wy/{site}/downstream',
        level: Perm.read,
        then: RetrieveOutputTreeAction.new,
      ),
    );
    final sent = api.calls.lastWhere((c) => c.op == 'invoke');
    expect((sent.key, sent.action), ('$_root/sys/links/mq', 'grant'));
    expect(
      sent.args,
      Value.from({'path': 'wy/{site}/downstream', 'level': 'read'}),
      reason: 'the path with {site} as the broker stores it',
    );
    expect(picked().readsNothing, isFalse);
    expect(picked().tree!.grants, [
      const Grant(key: 'wy/{site}/downstream', level: Perm.read),
    ]);
  });

  test('an ordinary output offers no upstreams and needs no grant; a link '
      'that does not answer reads as a tree that offers nothing', () async {
    await s.dispatchAndWait(ShowSitesAction());
    await s.dispatchAndWait(PickSiteNodeAction(_pg));
    expect(picked().readsByGrant, isFalse);
    expect(picked().readsNothing, isFalse);
    expect(picked().tree!.hasUpstreams, isFalse);
    expect(
      api.calls.where((c) => c.op == 'children' && c.key.endsWith('/pg')),
      isEmpty,
      reason: 'no add_upstream: its folders are not read',
    );

    api.metas.remove('$_root/downstream/mq');
    api.metas.remove('$_root/sys/links/mq');
    await s.dispatchAndWait(PickSiteNodeAction(_mq));
    final f = picked();
    expect(f.tree!.hasUpstreams, isFalse);
    expect(f.tree!.grants, isNull, reason: 'not read: nothing is claimed');
    expect(f.readsNothing, isFalse);
  });

  test('Sites watches the upstreams of the output picked alone, and lets go '
      'of every key it watched when it hides', () async {
    final before = s.state.live.watched;
    await s.dispatchAndWait(ShowSitesAction());
    final plain = s.state.peers.watching!;
    expect(plain.where((k) => k.contains('/mq/')), isEmpty);

    await s.dispatchAndWait(PickSiteNodeAction(_mq));
    expect(s.state.peers.watching!.length, plain.length + 2);
    expect(s.state.live.watched['$_root/downstream/mq/*/status'], 1);

    await s.dispatchAndWait(PickSiteNodeAction(_pg));
    expect(s.state.live.watched['$_root/downstream/mq/*/status'], isNull);
    expect(s.state.live.watched['$_root/downstream/pg/*/status'], 1);
    expect(s.state.peers.outputTree!.link, 'pg');

    s.dispatchSync(HideSitesAction());
    expect(s.state.peers.watching, isNull);
    expect(
      s.state.live.watched,
      before,
      reason: 'as many unwatched as watched',
    );

    // picked while hidden: nothing is watched
    await s.dispatchAndWait(PickSiteNodeAction(_mq));
    expect(s.state.live.watched, before);
  });

  test('the answer of a pick that is no longer on screen is dropped', () async {
    await s.dispatchAndWait(ShowSitesAction());
    api.metaDelay = const Duration(milliseconds: 20);
    final slow = s.dispatchAndWait(PickSiteNodeAction(_mq));
    await Future<void>.delayed(const Duration(milliseconds: 5));
    api.metaDelay = Duration.zero;
    await s.dispatchAndWait(PickSiteNodeAction(_pg));
    await slow;
    expect(s.state.peers.outputTree!.link, 'pg');
  });

  group('linkGrantsOf', () {
    test('no attr.grants: none; rows typed', () {
      expect(linkGrantsOf(null).orNull, isEmpty);
      expect(linkGrantsOf({'driver': const VStr('x')}).orNull, isEmpty);
      expect(
        linkGrantsOf({
          'grants': Value.from([
            {'path': 'wy/{site}/downstream', 'level': 'write'},
            {'path': 'wy/{site}/storage/a', 'level': 'read'},
          ]),
        }).orNull,
        [
          const Grant(key: 'wy/{site}/downstream', level: Perm.write),
          const Grant(key: 'wy/{site}/storage/a', level: Perm.read),
        ],
      );
    });

    test('what is not a grant is said with its field, never guessed', () {
      final seen = warnings();
      for (final bad in <Object>[
        'all',
        [
          {'level': 'read'},
        ],
        [
          {'path': 'wy/{site}/downstream', 'level': 'everything'},
        ],
      ]) {
        expect(
          linkGrantsOf({'grants': Value.from(bad)}).orWarn('sys/links/x'),
          isNull,
        );
      }
      expect(seen, hasLength(3));
      expect(seen[0], contains('grants'));
      expect(seen[1], contains('path'));
      expect(seen[2], contains('level'));
    });
  });

  test('the six platform links are known by their driver, in any form '
      '(ADR 0074)', () {
    expect(KnownLink.ofDriver('uplink-mqtt'), KnownLink.uplinkMqtt);
    expect(KnownLink.ofDriver('pkg:uplink-aws'), KnownLink.uplinkAws);
    expect(
      KnownLink.ofDriver('pkg:uplink-sparkplug-process'),
      KnownLink.uplinkSparkplug,
    );
    expect(KnownLink.ofDriver('uplink'), isNull, reason: 'no built-in one');
    expect(KnownLink.ofDriver('pkg:postgres')?.readsByGrant ?? false, isFalse);
    final platforms = [
      for (final k in KnownLink.values)
        if (k.readsByGrant) k,
    ];
    expect(platforms, hasLength(6));
    expect(
      [
        for (final k in platforms)
          if (k.commandsByGrant) k,
      ],
      [KnownLink.uplinkHomeassistant],
    );
    final c = catalogOf(
      drivers: [for (final k in platforms) k.wire],
      packages: const [],
    );
    expect(
      {for (final i in c) i.category},
      {const CatalogCategory.known(LinkCategory.platforms)},
    );
    expect({for (final i in c) i.tag}, {'UNS', 'SPB', 'TB', 'AZ', 'AWS', 'HA'});
  });
}
