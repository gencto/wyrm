import 'package:async_redux/async_redux.dart';
import 'package:business/redux/access/actions/poll_access_action.dart';
import 'package:business/redux/access/actions/retrieve_access_action.dart';
import 'package:business/redux/access/actions/set_selected_action.dart';
import 'package:business/redux/access/actions/set_shown_action.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/common/action.dart';
import 'package:business/redux/flows/actions/follow_flows_action.dart';
import 'package:business/redux/flows/actions/set_selected_flow_action.dart';
import 'package:business/redux/historian/actions/follow_history_action.dart';
import 'package:business/redux/historian/actions/pick_point_action.dart';
import 'package:business/redux/historian/actions/retrieve_series_action.dart';
import 'package:business/redux/historian/actions/set_range_action.dart';
import 'package:business/redux/historian/actions/set_selected_action.dart'
    as history;
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/site/actions/follow_sites_action.dart';
import 'package:business/redux/site/actions/switch_site_action.dart';
import 'package:business/redux/site/actions/view_site_action.dart';
import 'package:business/wyrm/shell.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/flow_run_state.dart';
import 'package:models/flow_step_state.dart';
import 'package:models/logging.dart';
import 'package:models/logging_type.dart';
import 'package:models/trend_range.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/fake_wyrm.dart';

/// History, Flows and Access keep their data fresh while their tab is shown
/// (owner report 2026-11-12): live lists and values for the first two, a
/// read every 10 s for Access; nothing stays open after a hide or for the
/// site left behind.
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

  /// Lets list events and one batch of live values (200 ms) through.
  Future<void> settle([int ms = 0]) =>
      Future<void>.delayed(Duration(milliseconds: ms));
  Future<void> batch() => settle(260);

  Set<String> listed() => depsOf(s).liveLists.listed;
  Set<String> subscribed() => depsOf(s).liveValues.watched;
  int calls(String op, String key, [String? action]) => api.calls
      .where((c) => c.op == op && c.key == key && c.action == action)
      .length;
  int now() => DateTime.now().toUtc().microsecondsSinceEpoch;

  Child node(String name, {String? display}) =>
      Child(name, NodeMeta(display: display));

  group('Site switcher', () {
    const down = 'wy/central/downstream';
    Child broker(String site) => Child(
      site,
      NodeMeta(is_: const TText('wy:broker'), attr: {'site': VStr(site)}),
    );
    Child link(String name) =>
        Child(name, NodeMeta(is_: const TText('wy:link')));
    List<String> sites() => [for (final c in s.state.site.choices) c.site];

    test('a broker authorized below comes into the switcher while it is '
        'shown, and goes when removed (owner report 2026-12-10)', () async {
      api.children_[down] = [link('mock')];
      await s.dispatchAndWait(FollowSitesAction(show: true));
      expect(listed(), contains(down));
      expect(sites(), ['central']);
      final reads = calls('children', down);

      // The first answer of the list is what was read: no read again.
      api.lists[down]!.add(ListRefreshed([link('mock')]));
      await settle(20);
      expect(calls('children', down), reads);

      // Authorize: the broker connects seconds later and is listed then.
      api.children_[down] = [link('mock'), broker('edge')];
      api.lists[down]!.add(ChildAdded(broker('edge')));
      await settle(20);
      expect(sites(), ['central', 'edge']);
      expect(s.state.site.choices.last.parent, 'central');
      expect(calls('children', down), reads + 1);

      // A link, or the broker's own change, reads nothing again.
      api.lists[down]!
        ..add(ChildAdded(link('modbus')))
        ..add(ChildChanged(broker('edge')));
      await settle(20);
      expect(calls('children', down), reads + 1);

      api.children_[down] = [link('mock')];
      api.lists[down]!.add(const ChildRemoved('edge'));
      await settle(20);
      expect(sites(), ['central']);

      await s.dispatchAndWait(FollowSitesAction(show: false));
      expect(listed(), isNot(contains(down)));
      expect(s.state.site.follow, isNull);
    });

    test('a broker that stops answering is told as away, and the brokers '
        'reached through it with it (owner report 2026-12-18)', () async {
      const edgeDown = 'wy/edge/downstream';
      api
        ..children_[down] = [link('mock'), broker('edge')]
        ..children_[edgeDown] = [broker('plant')];
      await s.dispatchAndWait(FollowSitesAction(show: true));
      expect(sites(), ['central', 'edge', 'plant']);
      // every broker that has brokers below it tells of them
      expect(
        subscribed(),
        containsAll(['$down/*/connected', '$edgeDown/*/connected']),
      );
      // nothing read yet: nothing said
      expect(awaySitesOf(s.state), isEmpty);

      void connected(String pattern, String node, bool v) =>
          api.subs[pattern]!.add(
            ValSample(
              pattern.replaceFirst('*', node),
              Sample(VBool(v), t: now()),
            ),
          );

      connected('$down/*/connected', 'edge', true);
      connected('$edgeDown/*/connected', 'plant', true);
      await batch();
      expect(awaySitesOf(s.state), isEmpty);

      // the far one goes: only it is away
      connected('$edgeDown/*/connected', 'plant', false);
      await batch();
      expect(awaySitesOf(s.state), {'plant'});

      // the near one goes: what is behind it is away too, whatever the
      // last value of its own point says
      connected('$edgeDown/*/connected', 'plant', true);
      connected('$down/*/connected', 'edge', false);
      await batch();
      expect(awaySitesOf(s.state), {'edge', 'plant'});

      connected('$down/*/connected', 'edge', true);
      await batch();
      expect(awaySitesOf(s.state), isEmpty);

      await s.dispatchAndWait(FollowSitesAction(show: false));
      expect(subscribed(), isNot(contains('$down/*/connected')));
      expect(subscribed(), isNot(contains('$edgeDown/*/connected')));
    });

    test('a broker that is away stays away while it is the site on screen '
        '(owner report 2026-12-19)', () async {
      api.children_[down] = [link('mock'), broker('edge')];
      await s.dispatchAndWait(FollowSitesAction(show: true));
      api.subs['$down/*/connected']!.add(
        ValSample('$down/edge/connected', Sample(const VBool(false), t: now())),
      );
      await batch();
      expect(awaySitesOf(s.state), {'edge'});

      // the switcher's keys are the home site's: a change of the site on
      // screen does not move them to that site, and keeps what they read
      await s.dispatchAndWait(SwitchSiteAction('edge'));
      await settle(20);
      expect(subscribed(), contains('$down/*/connected'));
      expect(awaySitesOf(s.state), {'edge'});

      await s.dispatchAndWait(SwitchSiteAction('central'));
      await settle(20);
      expect(subscribed(), contains('$down/*/connected'));
      expect(awaySitesOf(s.state), {'edge'});
    });
  });

  group('History', () {
    const base = 'wy/central/sys/history';
    const a = 'wy/central/downstream/m/a';
    const b = 'wy/central/downstream/m/b';

    Future<void> show() async {
      s.dispatchSync(FollowHistoryAction(show: true));
      await settle();
      api.lists[base]!.add(ListRefreshed([node('ahu'), node('vav')]));
      await settle();
      api.lists['$base/ahu']!.add(
        ListRefreshed([node('w0', display: a), node('w1', display: b)]),
      );
      await settle();
    }

    setUp(() {
      api
        ..children_['$base/vav'] = [node('w9', display: a)]
        ..children_['$base/boiler'] = [
          node('w1', display: a),
          node('w2', display: b),
        ]
        ..histories[a] = [
          // An hour and half an hour ago: buckets before the current one.
          HistRow(now() - 3600000000, const VFloat(1), Quality.good),
          HistRow(now() - 1800000000, const VFloat(2), Quality.good),
        ];
    });

    test('groups and watches come from live lists', () async {
      await show();
      final h = s.state.historian;
      expect(h.groups.map((g) => g.name), ['ahu', 'vav']);
      expect(h.selected, 'ahu');
      expect(h.groups.first.keys, [a, b]);
      // The selected group is listed live; the other is read once.
      expect(listed(), {base, '$base/ahu'});
      expect(calls('children', '$base/vav'), 1);
      expect(h.groups.last.keys, [a]);
      expect(calls('children', '$base/ahu'), 0);
    });

    test('a group added elsewhere appears, a removed one goes', () async {
      await show();
      api.lists[base]!.add(ChildAdded(node('boiler')));
      await settle(20);
      expect(s.state.historian.groups.map((g) => g.name), [
        'ahu',
        'vav',
        'boiler',
      ]);
      expect(s.state.historian.groups.last.keys, [a, b]);

      api.lists[base]!.add(const ChildRemoved('vav'));
      await settle();
      expect(s.state.historian.groups.map((g) => g.name), ['ahu', 'boiler']);

      // The selected group removed: the next one is shown and listed.
      api.lists[base]!.add(const ChildRemoved('ahu'));
      await settle();
      expect(s.state.historian.selected, 'boiler');
      expect(listed(), {base, '$base/boiler'});
    });

    test('a watch added or stopped elsewhere changes the points', () async {
      await show();
      s.dispatchSync(PickPointAction(b));
      api.lists['$base/ahu']!.add(ChildAdded(node('w2', display: 'k')));
      await settle();
      expect(s.state.historian.groups.first.keys, [a, b, 'k']);
      api.lists['$base/ahu']!.add(const ChildRemoved('w1'));
      await settle();
      expect(s.state.historian.groups.first.keys, [a, 'k']);
      // The picked point is no longer recorded: it leaves the trend.
      expect(s.state.historian.points, isEmpty);
      expect(subscribed(), isNot(contains(b)));
    });

    test('a new sample of a picked point extends its trend', () async {
      await show();
      s.dispatchSync(PickPointAction(a));
      await s.dispatchAndWait(RetrieveSeriesAction());
      expect(s.state.historian.series[a]!.length, 2);
      expect(subscribed(), contains(a));

      // The stored value, older than the read: nothing new.
      api.subs[a]!.add(
        ValSample(a, Sample(const VFloat(2), t: now() - 1800000000)),
      );
      await batch();
      expect(s.state.historian.series[a]!.length, 2);

      // One 5 min slot (the 24 h bucket, from the epoch): times read by
      // `now()` apart could fall in two slots. The next slot, so that the
      // read's first row is older than 1 h of it.
      final t = (now() ~/ 300000000 + 1) * 300000000 + 1000;
      api.subs[a]!.add(ValSample(a, Sample(const VFloat(7), t: t)));
      await batch();
      final series = s.state.historian.series[a]!;
      expect(series.length, 3);
      expect(series.last.value, 7);

      // A sample in the same bucket (24 h at 5 min) takes its place.
      api.subs[a]!.add(ValSample(a, Sample(const VBool(true), t: t + 1)));
      await batch();
      expect(s.state.historian.series[a]!.length, 3);
      expect(s.state.historian.series[a]!.last.value, 1);

      // Points older than the range drop off (1 h: the first one); 1 h is
      // drawn from raw rows, so every sample stays (spec trend.md §4).
      s.dispatchSync(SetRangeAction(TrendRange.hour));
      api.subs[a]!.add(ValSample(a, Sample(const VFloat(8), t: t + 2)));
      await batch();
      expect(s.state.historian.series[a]!.map((p) => p.value), [2, 1, 8]);

      // Unpicked: the point's subscription closes.
      s.dispatchSync(PickPointAction(a));
      expect(subscribed(), isNot(contains(a)));
    });

    test('the historian values and group settings are live', () async {
      await show();
      api.subs['$base/*']!.add(
        ValSample('$base/rows_written', Sample(const VInt(42), t: now())),
      );
      api.subs['$base/*/*']!.add(
        ValSample(
          '$base/ahu/logging_type',
          Sample(const VStr('Point Change'), t: now()),
        ),
      );
      await batch();
      final h = SelectHistorian(s.state);
      expect(h.shownStats['rows_written'], '42');
      expect(
        h.shownGroups.first.logging,
        const Logging.known(LoggingType.pointChange),
      );
    });

    test('another group moves the watch list; hide closes all', () async {
      await show();
      s
        ..dispatchSync(PickPointAction(a))
        ..dispatchSync(history.SetSelectedAction('vav'));
      expect(listed(), {base, '$base/vav'});
      expect(subscribed(), isNot(contains(a)));

      s.dispatchSync(FollowHistoryAction(show: false));
      expect(listed(), isEmpty);
      expect(subscribed(), isEmpty);
      expect(s.state.live.lists, isEmpty);
      expect(s.state.live.watched, isEmpty);
      expect(s.state.historian.follow, isNull);

      // Hidden: a list event of before changes nothing.
      api.lists[base]!.add(ChildAdded(node('late')));
      await settle();
      expect(s.state.historian.groups.map((g) => g.name), ['ahu', 'vav']);
    });

    test('a refused list is a quiet problem; one the user may not read is '
        'just empty', () async {
      await show();
      api.lists['$base/ahu']!.addError(
        WyrmException.of(Status.permissionDenied, ''),
      );
      await settle();
      expect(s.state.historian.groups.first.keys, isEmpty);
      expect(s.state.problems.items, isEmpty);

      api.lists[base]!.addError(WyrmException.of(Status.notFound, 'gone'));
      await settle();
      expect(s.state.historian.groups, isEmpty);
      final p = s.state.problems.items.single;
      expect(p.key, base);
      expect(p.quiet, isTrue);
    });

    test('a site switch closes the old site and opens the new', () async {
      await show();
      s.dispatchSync(ViewSiteAction('edge'));
      await settle();
      const edge = 'wy/edge/sys/history';
      expect(listed(), {edge});
      expect(subscribed(), {'$edge/*', '$edge/*/*'});
      expect(s.state.historian.groups, isEmpty);
      api.lists[edge]!.add(ListRefreshed([node('pumps')]));
      await settle();
      expect(s.state.historian.groups.map((g) => g.name), ['pumps']);
      expect(listed(), {edge, '$edge/pumps'});
    });
  });

  group('Flows', () {
    const df = 'wy/central/dataflows';
    final def = Value.from({
      'id': 'f',
      'nodes': {
        'in': {'type': 'subscribe', 'key': 'downstream/m/a'},
        'out': {'type': 'publish', 'key': 'storage/a'},
      },
      'edges': [
        ['in.out', 'out.in'],
      ],
    });

    Future<void> show() async {
      s.dispatchSync(FollowFlowsAction(show: true));
      await settle();
    }

    setUp(() {
      for (final id in ['f1', 'f2']) {
        api.invokes['$df/$id ▸ history'] = [
          VArray([def]),
        ];
      }
    });

    ValSample val(String id, int version, {int state = 0}) => ValSample(
      '$df/$id',
      Sample(
        Value.from({'version': version, 'state': state, 'deployed_by': 'u'}),
        t: now(),
      ),
    );

    test('flows come from the live list and are read once', () async {
      await show();
      expect(listed(), {df});
      // the flows' `~val`, and every run's progress (ADR 0076)
      expect(subscribed(), {'$df/*', '$df/*/progress/*'});
      api.subs['$df/*']!.add(val('f1', 1));
      await batch();
      api.lists[df]!.add(ListRefreshed([node('f1')]));
      await settle(20);
      final f = s.state.flows.table['f1']!;
      expect(f.blocks, 2);
      expect(f.version, 1);
      expect(calls('invoke', '$df/f1', 'history'), 1);
      expect(SelectFlows(s.state).shownTable['f1']!.running, isTrue);
    });

    test('a new flow appears, a removed one goes; a new version is read '
        'again, the same one is not', () async {
      await show();
      api.subs['$df/*']!.add(val('f1', 1));
      await batch();
      api.lists[df]!.add(ListRefreshed([node('f1')]));
      await settle(20);
      s.dispatchSync(SetSelectedFlowAction('f1'));

      api.lists[df]!.add(ChildAdded(node('f2')));
      await settle(20);
      expect(s.state.flows.view, ['f1', 'f2']);
      expect(calls('invoke', '$df/f2', 'history'), 1);

      // The same version again (a state change): no read.
      api.subs['$df/*']!.add(val('f1', 1, state: 2));
      await batch();
      expect(calls('invoke', '$df/f1', 'history'), 1);
      expect(SelectFlows(s.state).shownTable['f1']!.problem, 'error');

      // Deployed again elsewhere: its definition is read again.
      api.subs['$df/*']!.add(val('f1', 2));
      await batch();
      await settle(20);
      expect(calls('invoke', '$df/f1', 'history'), 2);
      expect(s.state.flows.table['f1']!.version, 2);

      api.lists[df]!.add(const ChildRemoved('f1'));
      await settle();
      expect(s.state.flows.view, ['f2']);
      expect(s.state.flows.selectedFlow, isNull);
    });

    test('a new version with steps brings the progress column and its run, '
        'without a reload; one without steps takes them away', () async {
      await show();
      api.subs['$df/*']!.add(val('f1', 1));
      await batch();
      api.lists[df]!.add(ListRefreshed([node('f1')]));
      await settle(20);
      expect(s.state.flows.table['f1']!.steps, isEmpty);
      expect(SelectFlows(s.state).runOf('f1'), isNull);

      // Deployed again with two steps (ADR 0076).
      api.invokes['$df/f1 ▸ history'] = [
        VArray([
          Value.from({
            'id': 'f1',
            'version': 2,
            'nodes': {
              'backup': {'type': 'step', 'id': 'backup', 'title': 'Back up'},
              'notify': {'type': 'step', 'id': 'notify'},
            },
            'edges': [
              ['backup.state', 'notify.running'],
            ],
          }),
        ]),
      ];
      api.subs['$df/*']!.add(val('f1', 2));
      await batch();
      await settle(20);
      expect(
        [for (final x in s.state.flows.table['f1']!.steps) x.name],
        ['backup', 'notify'],
      );
      // No progress read yet: the steps are there, their state not known.
      final waiting = SelectFlows(s.state).runOf('f1')!;
      expect([for (final x in waiting.steps) x.state], [null, null]);

      // The run arrives on the one pattern subscription of every flow.
      api.subs['$df/*/progress/*']!.add(
        ValSample(
          '$df/f1/progress/main',
          Sample(
            Value.from({
              'pipeline': 'main',
              'run': 4,
              'state': 'running',
              'start': now(),
              'steps': {
                'backup': {'state': 'done'},
                'notify': {'state': 'running', 'message': 'mail 1 of 2'},
              },
            }),
            t: now(),
          ),
        ),
      );
      await batch();
      final run = SelectFlows(s.state).runOf('f1')!;
      expect(
        (run.number, run.state, run.stale),
        (4, FlowRunState.running, false),
      );
      expect(
        [for (final x in run.steps) x.state],
        [
          FlowStepState.done,
          FlowStepState.running,
        ],
      );
      expect(run.steps.last.message, 'mail 1 of 2');
      expect(SelectFlows(s.state).ticking, isTrue);

      // A version without steps: no run, no column.
      api.invokes['$df/f1 ▸ history'] = [
        VArray([def]),
      ];
      api.subs['$df/*']!.add(val('f1', 3));
      await batch();
      await settle(20);
      expect(s.state.flows.table['f1']!.steps, isEmpty);
      expect(SelectFlows(s.state).runOf('f1'), isNull);
    });

    test('hide and a site switch close the subscriptions', () async {
      await show();
      s.dispatchSync(ViewSiteAction('edge'));
      expect(listed(), {'wy/edge/dataflows'});
      expect(subscribed(), {
        'wy/edge/dataflows/*',
        'wy/edge/dataflows/*/progress/*',
      });
      s.dispatchSync(FollowFlowsAction(show: false));
      expect(listed(), isEmpty);
      expect(subscribed(), isEmpty);
      expect(s.state.flows.follow, isNull);
    });
  });

  group('Access', () {
    test('a poll reads again while shown, keeps the selection, and stops '
        'after hide', () async {
      login.session.userTable['ann'] = const GatewayUser('ann', ['viewer']);
      s.dispatchSync(SetShownAction(true));
      await s.dispatchAndWait(RetrieveAccessAction());
      s.dispatchSync(SetSelectedAction('ann'));
      expect(s.state.access.users.map((u) => u.name), ['ann']);

      // Made elsewhere: the next poll shows it.
      login.session.userTable['bob'] = const GatewayUser('bob', ['operator']);
      await s.dispatchAndWait(PollAccessAction());
      expect(s.state.access.users.map((u) => u.name), ['ann', 'bob']);
      expect(s.state.access.selected, 'ann');

      s.dispatchSync(SetShownAction(false));
      login.session.userTable['cy'] = const GatewayUser('cy', ['viewer']);
      await s.dispatchAndWait(PollAccessAction());
      expect(s.state.access.users.map((u) => u.name), ['ann', 'bob']);
    });

    test('a poll is not in Wait (no sweep bar) and is silent', () {
      expect(PollAccessAction(), isNot(isA<WaitingAction>()));
    });
  });
}
