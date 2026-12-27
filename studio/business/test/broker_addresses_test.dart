import 'dart:async';
import 'dart:io';

import 'package:business/persistor.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/device/actions/load_keyed_brokers_action.dart';
import 'package:business/redux/login/actions/choose_gateway_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/probe_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/wyrm/broker_addresses.dart';
import 'package:business/wyrm/log_in_page.dart';
import 'package:business/wyrm/session.dart';
import 'package:device_key/testing.dart';
import 'package:fake_async/fake_async.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/access_token_ask.dart';
import 'package:models/answer_fault.dart';
import 'package:models/ca_pin.dart';
import 'package:models/found_gateway.dart';
import 'package:models/known_broker.dart';
import 'package:storage/storage.dart';

import 'support/fake_wyrm.dart';

const _plant = 'https://plant.local:8446';
const _edge = 'https://edge.local:8446';
const _cloud = 'https://plant.example.com';
const _silent = GatewayProbe.noAnswer(AnswerFault.timedOut());

/// A login whose gateways answer by host: [slow] ones never do.
final class _Hosts extends FakeLogin {
  _Hosts(this.up, {this.slow = const {}, super.session});

  /// The hosts that answer now.
  Map<String, GatewayProbe> up;
  final Set<String> slow;

  @override
  Future<GatewayProbe> probe(
    GatewayAddress gateway, {
    Duration timeout = const Duration(seconds: 5),
  }) => slow.contains(gateway.uri.host)
      ? Future.delayed(timeout, () => _silent)
      : Future.value(up[gateway.uri.host] ?? _silent);
}

FakeSession _session(String base, {String? tunnel}) => FakeSession(
  baseUri: Uri.parse(base),
  who: identityOf(
    subject: 'user:olena',
    site: 'plant',
    roles: const ['engineer'],
    max: 'write',
  ).copyWith(tunnel: tunnel),
);

/// One broker, two addresses (docs/design/specs/login.md §3.1): the plant's
/// network and Cloudflare Tunnel.
void main() {
  final both = {
    _plant: const KnownBroker(
      site: 'plant',
      tunnel: _cloud,
      proven: true,
      at: 1,
    ),
  }.lock;

  AppState page({
    required String gateway,
    List<String> recent = const [],
    IMap<String, KnownBroker> known = const IMapConst({}),
    bool pinned = true,
  }) => AppState.initial().copyWith
      .login(
        gateway: gateway,
        user: 'olena',
        password: 'typed',
        recent: recent.lock,
        known: known,
      )
      .copyWith
      .discovery(
        pins: IMap({
          if (pinned)
            _plant: const CaPin(origin: _plant, ca: 'AA==', code: 'c0de'),
        }),
      );

  List<String> addresses(String text) => [
    for (final g in brokerAddresses(text, both)) g.origin,
  ];

  test('the tunnel comes last, once, and only for its broker', () {
    expect(addresses(_plant), [_plant, _cloud]);
    expect(addresses('$_plant, $_edge'), [_plant, _edge, _cloud]);
    expect(addresses('$_plant, $_cloud'), [_plant, _cloud]);
    expect(addresses(_edge), [_edge]);
    expect(addresses(''), isEmpty);
  });

  test('a private address, by the host alone', () {
    for (final (text, local) in [
      ('http://127.0.0.1:8445', true),
      ('https://10.0.7.21:8446', true),
      ('https://172.31.0.1', true),
      ('https://172.32.0.1', false),
      ('https://192.168.1.4', true),
      ('https://8.8.8.8', false),
      ('https://[::1]:8445', true),
      ('https://[fd00::1]:8445', true),
      ('https://[2001:db8::1]', false),
      ('https://plant.local:8446', true),
      ('https://plant', true),
      ('https://plant.example.com', false),
      ('https://local.example.com', false),
    ]) {
      expect(isLocalAddress(Uri.parse(text)), local, reason: text);
    }
  });

  group('the route', () {
    test('the plant answers: its address, though the tunnel does too', () {
      final p = BrokerProbe(
        _Hosts({
          'plant.local': const GatewayProbe.answered(12),
          'plant.example.com': const GatewayProbe.answered(3),
        }),
        brokerAddresses(_plant, both),
      );
      return p.first.then((_) => expect(p.best?.origin, _plant));
    });

    test('a home address that never answers holds nobody up for more than a '
        'second', () {
      fakeAsync((async) {
        final p = BrokerProbe(
          _Hosts(
            {'plant.example.com': const GatewayProbe.answered(84)},
            slow: {'plant.local'},
          ),
          brokerAddresses(_plant, both),
        );
        var done = false;
        unawaited(p.first.then((_) => done = true));
        async.elapse(const Duration(milliseconds: 900));
        expect(done, isFalse, reason: 'the plant may still answer');
        async.elapse(const Duration(milliseconds: 200));
        expect(done, isTrue);
        expect([for (final g in p.order) g.origin], [_cloud, _plant]);
        async.elapse(const Duration(seconds: 5));
        expect(p.found[_plant]?.answered, isFalse);
        expect(async.pendingTimers, isEmpty);
      });
    });

    test('nobody answers: the end once all have said so', () async {
      final p = BrokerProbe(_Hosts({}), brokerAddresses(_plant, both));
      await p.first;
      expect(p.best, isNull);
      expect(p.found.keys, {_plant, _cloud});
    });
  });

  test('away from the plant the log-in goes through Cloudflare, and the card '
      'is still the one of the plant', () async {
    final login = _Hosts({
      'plant.example.com': const GatewayProbe.answered(84),
    }, session: _session(_cloud, tunnel: _cloud));
    final s = fakeStore(
      login: login,
      initial: page(gateway: _plant, recent: [_plant], known: both),
    );
    await s.dispatchAndWait(ProbeGatewayAction());
    final line = SelectLogin(s.state).broker;
    expect(
      (line.label, line.route, line.ms),
      (
        'plant',
        BrokerRoute.cloudflare,
        84,
      ),
    );

    await s.dispatchAndWait(LogInAction());
    expect(login.gateways, [Uri.parse(_cloud), Uri.parse(_plant)]);
    expect(s.state.login.recent, [_plant]);
    expect(s.state.login.known.keys, [_plant]);
    expect(s.state.login.known[_plant]!.tunnel, _cloud);
  });

  test('a session at the plant joins the card of its tunnel address, with '
      'the device key made there', () async {
    final settings = InMemoryKeyValueStorage();
    final records = DeviceRecords(settings);
    await records.write(
      _cloud,
      'olena',
      const DeviceRecord(site: 'plant', deviceId: 'd1', alias: 'k1'),
    );
    final s = fakeStore(
      login: FakeLogin(session: _session(_plant, tunnel: _cloud))
        ..same = {_cloud},
      settings: settings,
      initial: page(
        gateway: _plant,
        recent: [_edge, _cloud],
        known: {_cloud: const KnownBroker(site: 'plant', tunnel: _cloud)}.lock,
      ),
    );
    await s.dispatchAndWait(LogInAction());
    expect(s.state.login.recent, [_plant, _edge]);
    expect(s.state.login.known.keys, [_plant]);
    expect((await records.read(_plant, 'olena')).alias, 'k1');
    expect((await records.read(_cloud, 'olena')).usable, isFalse);
  });

  test('an address that is not proven stays the other broker’s: its card, '
      'its key, and what is typed', () async {
    final settings = InMemoryKeyValueStorage();
    final records = DeviceRecords(settings);
    await records.write(
      _cloud,
      'olena',
      const DeviceRecord(site: 'other', deviceId: 'd1', alias: 'k1'),
    );
    const other = KnownBroker(site: 'other', at: 1);
    for (final (user, same, pinned) in [
      ('olena', <String>{}, true),
      // a session there of somebody else proves nothing
      ('bohdan', {_cloud}, true),
      // and nothing does without a CA to compare
      ('olena', {_cloud}, false),
    ]) {
      final s = fakeStore(
        login: FakeLogin(session: _session(_plant, tunnel: _cloud))
          ..same = same,
        settings: settings,
        initial: page(
          gateway: _plant,
          recent: [_plant, _cloud],
          known: {_cloud: other}.lock,
          pinned: pinned,
        ).copyWith.login(user: user),
      );
      await s.dispatchAndWait(LogInAction());
      final login = s.state.login;
      expect(login.recent, [_plant, _cloud], reason: user);
      expect(login.known[_cloud], other);
      expect(login.known[_plant]!.tunnel, _cloud, reason: 'one more way');
      expect(login.known[_plant]!.proven, isFalse);
      expect((await records.read(_cloud, 'olena')).alias, 'k1');
      expect((await records.read(_plant, 'olena')).usable, isFalse);
      expect(
        foundRowsOf(
          [const FoundGateway(site: 'other', url: _cloud)],
          recent: [_plant].lock,
          known: login.known,
        ),
        hasLength(1),
      );

      await s.dispatchAndWait(ChooseGatewayAction(_cloud));
      expect(s.state.login.gateway, _cloud);
    }
  });

  test('a site cannot write the line of another broker', () async {
    final persistor = AppPersistor(InMemoryKeyValueStorage());
    await persistor.persistDifference(
      lastPersistedState: AppState.initial(),
      newState: page(
        gateway: _plant,
        recent: [_plant, _edge],
        known: {
          _plant: const KnownBroker(site: 'x\n$_edge 1 $_cloud 1 edge'),
        }.lock,
      ),
    );
    expect((await persistor.readState())!.login.known, isEmpty);
  });

  test('a gateway without a tunnel ends the one known; one reached through '
      'it does not', () async {
    Future<String?> tunnelAfter(String base) async {
      final s = fakeStore(
        login: FakeLogin(session: _session(base)),
        initial: page(gateway: _plant, known: both),
      );
      await s.dispatchAndWait(LogInAction());
      return s.state.login.known[_plant]!.tunnel;
    }

    expect(await tunnelAfter(_plant), isNull);
    expect(await tunnelAfter(_cloud), _cloud);
  });

  test('only an address of the broker teaches, and only an https one is '
      'taken', () async {
    for (final (base, told) in [
      ('https://stranger.example', _cloud),
      (_plant, 'http://plant.example.com'),
      (_plant, 'https://user:pw@plant.example.com'),
      (_plant, '$_cloud, https://stranger.example'),
    ]) {
      final s = fakeStore(
        login: FakeLogin(session: _session(base, tunnel: told)),
        initial: page(gateway: _plant),
      );
      await s.dispatchAndWait(LogInAction());
      expect(
        s.state.login.known[_plant]?.tunnel,
        isNull,
        reason: '$base $told',
      );
    }
  });

  test('the tunnel address typed picks the broker of the list', () async {
    final s = fakeStore(
      initial: page(gateway: '', recent: [_edge, _plant], known: both),
    );
    await s.dispatchAndWait(ChooseGatewayAction('$_cloud/'));
    expect(s.state.login.gateway, _plant);
  });

  test('a broker is in the list once, with the standby typed last', () {
    expect(
      remembered([_edge, _plant].lock, '$_plant, $_edge'),
      ['$_plant, $_edge', _edge],
    );
  });

  test('the lines of the list', () async {
    final s = fakeStore(
      login: _Hosts({
        'plant.local': const GatewayProbe.answered(12),
        'kyiv.example.com': const GatewayProbe.noAnswer(
          AnswerFault.access(AccessTokenAsk.token),
        ),
      }),
      initial:
          page(
            gateway: '',
            recent: [_plant, 'https://kyiv.example.com', _edge],
            known: both.add(
              _edge,
              const KnownBroker(site: 'plant', at: 1798000000),
            ),
          ).copyWith.device(
            keyed: {_plant}.lock,
          ),
    );
    for (final r in s.state.login.recent) {
      await s.dispatchAndWait(ProbeGatewayAction(r));
    }
    final lines = SelectLogin(s.state).brokers;
    expect(
      [for (final b in lines) (b.label, b.reach, b.route, b.keyed)],
      [
        // two brokers of one site: their hosts tell them apart
        ('plant:8446', BrokerReach.answered, BrokerRoute.local, true),
        ('kyiv', BrokerReach.accessAsked, BrokerRoute.other, false),
        ('edge:8446', BrokerReach.down, BrokerRoute.local, false),
      ],
    );
    expect(lines.last.seen, isNotNull);
    expect(lines[1].host, 'kyiv.example.com');
  });

  test('why each address is silent', () async {
    final s = fakeStore(
      login: _Hosts({
        'plant.local': const GatewayProbe.noAnswer(AnswerFault.noRoute()),
      }),
      initial: page(gateway: _plant, known: both),
    );
    await s.dispatchAndWait(ProbeGatewayAction());
    expect(
      [for (final a in SelectLogin(s.state).silent) (a.host, a.why)],
      [
        ('plant.local:8446', const AnswerFault.noRoute()),
        ('plant.example.com', const AnswerFault.timedOut()),
      ],
    );
  });

  test('a log-in cut after a good probe says why', () async {
    final s = fakeStore(
      login: FakeLogin(error: const WebSocketException('no upgrade', 403)),
      initial: page(gateway: 'https://plant.example.com'),
    );
    await s.dispatchAndWait(SetUserAction('olena'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
    expect(
      [for (final a in SelectLogin(s.state).silent) (a.host, a.why)],
      [('plant.example.com', const AnswerFault.http(403))],
    );
  });

  test('a found gateway that is in the list is not shown twice', () {
    FoundGateway found(String site, String url) =>
        FoundGateway(site: site, url: url);
    final rows = foundRowsOf(
      [found('plant', _cloud), found('edge', _edge)],
      recent: [_plant].lock,
      known: both,
    );
    expect([for (final r in rows) r.site], ['edge']);
  });

  test('the brokers with a key here, while it can be used', () async {
    Future<ISet<String>> keyed(FakeDeviceKey? keys) async {
      final settings = InMemoryKeyValueStorage();
      await DeviceRecords(settings).write(
        _plant,
        'olena',
        const DeviceRecord(deviceId: 'd1', alias: 'k1'),
      );
      final s = fakeStore(
        keys: keys,
        settings: settings,
        initial: page(gateway: '', recent: [_plant, _edge]),
      );
      await s.dispatchAndWait(LoadKeyedBrokersAction());
      return s.state.device.keyed;
    }

    expect(await keyed(FakeDeviceKey()), {_plant});
    expect(await keyed(null), isEmpty);
  });

  test('kept with the list, and gone with Remember off', () async {
    final persistor = AppPersistor(InMemoryKeyValueStorage());
    final before = AppState.initial();
    final now = page(
      gateway: _plant,
      recent: [_plant, _edge],
      known: both
          .add(_edge, const KnownBroker(site: 'edge'))
          .add('https://left.local', const KnownBroker(site: 'left')),
    );
    await persistor.persistDifference(
      lastPersistedState: before,
      newState: now,
    );
    expect((await persistor.readState())!.login.known.unlock, {
      _plant: const KnownBroker(
        site: 'plant',
        tunnel: _cloud,
        proven: true,
        at: 1,
      ),
      _edge: const KnownBroker(site: 'edge'),
    });

    await persistor.persistDifference(
      lastPersistedState: now,
      newState: now.copyWith.login(remember: false),
    );
    expect((await persistor.readState())!.login.known, isEmpty);
  });
}
