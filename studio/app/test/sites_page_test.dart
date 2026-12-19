import 'package:app/connectors/sites_page_connector.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:models/link_state.dart';
import 'package:models/live_value.dart';
import 'package:models/plain_value.dart';
import 'package:models/site_node.dart';
import 'package:models/site_pick.dart';
import 'package:ui/buttons/button.dart';
import 'package:ui/containers/upstream_card.dart';
import 'package:ui/indicators/status_pill.dart';
import 'package:ui/pages/sites_page.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/screen_app.dart';
import 'support/sites_fixture.dart';

/// Sites as the store makes it (studio-rules, step 1): every word of the
/// map and of the inspector of each kind of node, in English and
/// Ukrainian, every dialog, and what each control does to the state and
/// the fake broker — not which actions ran, so it holds before and after
/// the rewrite. Where its links lead: `sites_page_links_test.dart`.
void main() {
  final words = ScreenWords('sites');

  Future<ScreenApp> shown(
    WidgetTester t, {
    bool config = true,
    SitePick? selected,
    Locale locale = const Locale('en'),
  }) async {
    final app = ScreenApp(config: config);
    sitesBroker(app.api);
    await app.logIn(t);
    app.put((s) => withSites(s, selected: selected));
    await app.pump(t, const SitesPageConnector(), locale: locale);
    // the upstream's values are collected for 1.2 s, after a value read
    // for up to 2 s
    await app.settle(t, rounds: 50);
    return app;
  }

  List<String> on(WidgetTester t, ScreenApp app) =>
      app.words(t, find.byType(SitesPage));

  List<String> dialog(WidgetTester t, ScreenApp app) =>
      app.words(t, find.byType(Dialog));

  Finder onPage(String text) =>
      find.descendant(of: find.byType(SitesPage), matching: find.text(text));

  final inDialog = find.descendant(
    of: find.byType(Dialog),
    matching: find.byType(Button),
  );

  Future<void> tap(WidgetTester t, ScreenApp app, Finder f) async {
    await t.ensureVisible(f.first);
    await t.tap(f.first);
    await app.settle(t, rounds: 50);
  }

  Future<void> type(WidgetTester t, int field, String text) async {
    await t.enterText(
      find
          .descendant(of: find.byType(Dialog), matching: find.byType(TextField))
          .at(field),
      text,
    );
    await t.pump();
  }

  group('every word', () {
    for (final (name, selected) in [
      ('self', null),
      ('upstream', const SitePick(SiteNode.upstream, 'central')),
      ('downstream', const SitePick(SiteNode.downstream, 'line1')),
      ('waiting broker', const SitePick(SiteNode.waiting, 'line2')),
      ('waiting link', const SitePick(SiteNode.waiting, 'field-x')),
      ('device', const SitePick(SiteNode.device, 'field-gw')),
      ('relayed', const SitePick(SiteNode.relayed, 'line3')),
      ('output platform', const SitePick(SiteNode.output, 'mqtt-cloud')),
      ('output link', const SitePick(SiteNode.output, 'pg-history')),
    ]) {
      testWidgets('the map, $name picked', (t) async {
        final app = await shown(t, selected: selected);
        words.check(name, on(t, app));
        await app.leave(t);
      });
    }
    testWidgets('without config on sys', (t) async {
      final app = await shown(t, config: false);
      words.check('no config', on(t, app));
      await app.leave(t);
    });
    testWidgets('without config, a waiting broker picked', (t) async {
      final app = await shown(
        t,
        config: false,
        selected: const SitePick(SiteNode.waiting, 'line2'),
      );
      words.check('no config broker', on(t, app));
      await app.leave(t);
    });
    testWidgets('in Ukrainian', (t) async {
      final app = await shown(t, locale: const Locale('uk'));
      words.check('uk', on(t, app));
      await tap(t, app, onPage('line1'));
      words.check('uk downstream', on(t, app));
      await app.leave(t);
      await S.load(const Locale('en'));
    });
  });

  testWidgets('Sites reads its tables and watches sys while shown', (t) async {
    final app = await shown(t);
    final s = app.store.state;
    expect(s.peers.view, [
      'upstream:central',
      'downstream:line1',
      'relayed:line3',
      'device:field-gw',
    ]);
    expect(s.quarantine.view, ['line2', 'field-x']);
    expect(s.links.view, ['modbus', 'mqtt-cloud', 'pg-history', 'field-gw']);
    expect(s.live.watched.keys, containsAll(['$plant/sys/version']));
    await app.leave(t);
    expect(
      app.store.state.live.watched.keys,
      isNot(contains('$plant/sys/version')),
    );
  });

  testWidgets('the top layer holds the brokers above and the outputs '
      '(ADR 0056), each output with its state, last send and backlog', (
    t,
  ) async {
    final app = await shown(t);
    double top(String name) => t.getTopLeft(onPage(name).first).dy;
    // one row: the upstream and both outputs, this broker under them
    expect(top('mqtt-cloud'), closeTo(top('central'), 20));
    expect(top('pg-history'), closeTo(top('central'), 20));
    expect(top('plant'), greaterThan(top('central')));
    expect(top('line1'), greaterThan(top('plant')));
    // a link's output: its category, its own status, what waits
    expect(onPage('History sync · connected'), findsOneWidget);
    expect(onPage('${S.current.outputNothingSent} · 120 waiting'), findsOne);
    // a send arrives: the card says when, in the clock of this machine
    final sent = DateTime.utc(2026, 12, 4, 9, 15, 30);
    app.put(
      (s) => s.copyWith.live(
        values: s.live.values.add(
          '$plant/downstream/pg-history/last_sent',
          LiveValue(
            time: sent,
            value: const PlainValue.text('2026-12-04T09:15:30Z'),
          ),
        ),
      ),
    );
    await app.settle(t);
    expect(
      onPage(
        '${S.current.outputSentAt(Formats.clockSeconds(sent))} · 120 waiting',
      ),
      findsOne,
    );
    // the header offers Add output beside Connect to an upstream
    expect(
      find.descendant(
        of: find.byType(SitesPage),
        matching: find.widgetWithText(Button, S.current.addOutput),
      ),
      findsOne,
    );
    expect(
      app.store.state.live.watched.keys,
      containsAll([
        '$plant/sys/links/*/state',
        '$plant/downstream/*/backlog',
        '$plant/downstream/*/status',
      ]),
    );
    expect(
      app.store.state.live.watched.keys.where((k) => k.contains('/uplink/')),
      isEmpty,
      reason: 'no broker has a built-in uplink since ADR 0074',
    );
    expect(
      app.store.state.live.watched.keys,
      isNot(contains('$plant/downstream/mqtt-cloud/*/status')),
      reason: "a platform link's upstreams are watched only while it is picked",
    );
    await app.leave(t);
    expect(
      app.store.state.live.watched.keys.where((k) => k.contains('downstream')),
      isEmpty,
      reason: 'hidden, Sites lets go of every key it watched',
    );
  });

  testWidgets('a broker before ADR 0056: no outputs, no Add output', (
    t,
  ) async {
    final app = ScreenApp();
    sitesBroker(app.api);
    app.api.metas['$plant/sys/upstream'] = NodeMeta();
    await app.logIn(t);
    app.put(withSites);
    await app.pump(t, const SitesPageConnector());
    await app.settle(t, rounds: 50);
    expect(onPage('pg-history'), findsNothing);
    expect(onPage('mqtt-cloud'), findsNothing);
    expect(onPage(S.current.addOutput), findsNothing);
    await app.leave(t);
  });

  testWidgets('a node of the map picks it', (t) async {
    final app = await shown(t);
    expect(app.store.state.peers.selectedPeer, isNull);
    await tap(t, app, onPage('central'));
    expect(
      app.store.state.peers.selectedPeer,
      const SitePick(SiteNode.upstream, 'central'),
    );
    await tap(t, app, onPage('link:field-x'));
    expect(
      app.store.state.peers.selectedPeer,
      const SitePick(SiteNode.waiting, 'field-x'),
    );
    await app.leave(t);
  });

  testWidgets('Connect to an upstream: the form of sys/upstream add', (
    t,
  ) async {
    final app = await shown(t);
    // The form of sys/upstream ▸ add, read first, opens at the first tap
    // (before the rules rewrite it opened only at the second: the
    // connector read the detail from the state it was built with).
    await tap(t, app, find.widgetWithText(Button, 'Connect to an upstream'));
    words.check('connect dialog', dialog(t, app));
    await type(t, 0, 'quic://central.example:7447');
    await tap(t, app, inDialog.last);
    final call = app.calls('add').where((c) => c.key.endsWith('upstream'));
    expect(call.single.key, '$plant/sys/upstream');
    expect('${call.single.args}', contains('quic://central.example:7447'));
    expect(find.byType(Dialog), findsNothing);
    await app.leave(t);
  });

  testWidgets('Token for a site below: issued, then shown', (t) async {
    final app = await shown(t);
    await tap(t, app, find.widgetWithText(Button, 'Token for a site below'));
    words.check('token dialog', dialog(t, app));
    await tap(t, app, inDialog.last);
    final call = app.calls('add').where((c) => c.key.endsWith('tokens'));
    expect(call.single.args, Value.from({'count': 1, 'hours': 24}));
    // The token the broker gave, shown once (before the rules rewrite the
    // dialog kept its form: it read the answer from a state built before).
    words.check('token issued', dialog(t, app));
    await app.leave(t);
  });

  testWidgets('the inspector of this broker opens the same dialogs', (
    t,
  ) async {
    final app = await shown(t);
    await tap(t, app, find.text('sys/tokens add'));
    expect(find.byType(Dialog), findsOneWidget);
    expect(dialog(t, app).first, 'Token for a site below');
    await t.tapAt(Offset.zero);
    await app.settle(t);
    await tap(t, app, find.text('sys/upstream add'));
    expect(dialog(t, app).first, 'Connect to an upstream');
    await app.leave(t);
  });

  testWidgets('Deauthorize asks, then deauthorizes the broker below', (
    t,
  ) async {
    final app = await shown(
      t,
      selected: const SitePick(SiteNode.downstream, 'line1'),
    );
    await tap(t, app, find.text('deauthorize'));
    words.check('deauthorize dialog', dialog(t, app));
    final reads = app.calls('children').length;
    await tap(t, app, inDialog.last);
    final call = app.calls('deauthorize').single;
    expect(call.key, '$plant/sys/quarantine');
    expect(call.args, Value.from({'link': 'line1'}));
    // the peers are read again
    expect(app.calls('children').length, greaterThan(reads));
    await app.leave(t);
  });

  testWidgets('Approve lets the waiting broker in', (
    t,
  ) async {
    final app = await shown(
      t,
      selected: const SitePick(SiteNode.waiting, 'line2'),
    );
    await t.enterText(
      find
          .descendant(
            of: find.byType(SitesPage),
            matching: find.byType(TextField),
          )
          .first,
      'SHA256:ab12…',
    );
    await t.pump();
    await t.ensureVisible(find.widgetWithText(Button, 'Approve'));
    await tap(t, app, find.widgetWithText(Button, 'Approve'));
    final approve = app.calls('approve').single;
    expect(approve.key, '$plant/sys/quarantine/line2');
    expect('${approve.args}', contains('SHA256:ab12…'));
    await app.leave(t);
  });

  testWidgets('Reject asks, then rejects the waiting broker', (t) async {
    final app = await shown(
      t,
      selected: const SitePick(SiteNode.waiting, 'line2'),
    );
    await t.ensureVisible(find.widgetWithText(Button, 'Reject'));
    await tap(t, app, find.widgetWithText(Button, 'Reject'));
    words.check('reject dialog', dialog(t, app));
    await tap(t, app, inDialog.last);
    expect(app.calls('reject').single.key, '$plant/sys/quarantine/line2');
    await app.leave(t);
  });

  group('a platform link picked (ADR 0074)', () {
    const mqtt = SitePick(SiteNode.output, 'mqtt-cloud');
    const node = '$plant/downstream/mqtt-cloud';

    Finder onCard(String text) => find.descendant(
      of: find.byType(UpstreamCard),
      matching: find.widgetWithText(Button, text),
    );

    int metaReads(ScreenApp app, String key) =>
        app.api.calls.where((c) => c.op == 'meta' && c.key == key).length;

    testWidgets('its upstreams by the tree, watched while it is picked', (
      t,
    ) async {
      final app = await shown(t, selected: mqtt);
      expect(find.byType(UpstreamCard), findsOneWidget);
      expect(
        app.store.state.live.watched.keys,
        containsAll(['$node/*/status', '$node/*/error']),
      );
      await tap(t, app, onPage('pg-history'));
      expect(find.byType(UpstreamCard), findsNothing);
      expect(
        app.store.state.live.watched.keys,
        isNot(contains('$node/*/status')),
      );
      await app.leave(t);
    });

    testWidgets("Add upstream is the form of the node's add_upstream", (
      t,
    ) async {
      final app = await shown(t, selected: mqtt);
      final reads = metaReads(app, node);
      await tap(t, app, onPage('Add MQTT upstream'));
      words.check('add upstream dialog', dialog(t, app));
      await type(t, 0, 'factory-2');
      await type(t, 1, 'mqtts://uns.example:8883');
      await tap(t, app, inDialog.last);
      final call = app.calls('add_upstream').single;
      expect(call.key, node);
      expect('${call.args}', contains('mqtts://uns.example:8883'));
      expect(find.byType(Dialog), findsNothing);
      expect(metaReads(app, node), greaterThan(reads), reason: 'read again');
      await app.leave(t);
    });

    testWidgets('Remove of an upstream asks first; Test connection runs and '
        'shows its answer', (t) async {
      final app = await shown(t, selected: mqtt);
      await tap(t, app, onCard('Remove'));
      words.check('remove upstream dialog', dialog(t, app));
      expect(app.calls('remove'), isEmpty);
      await tap(t, app, inDialog.last);
      expect(app.calls('remove').single.key, '$node/factory');

      await tap(t, app, onCard('Test connection'));
      expect(app.calls('test_connection').single.key, '$node/factory');
      words.check('test connection answer', dialog(t, app));
      await app.leave(t);
    });

    testWidgets('Grant access: the form filled with the site downstream; '
        'nothing is given before it is sent', (t) async {
      final app = await shown(t, selected: mqtt);
      final reads = metaReads(app, '$plant/sys/links/mqtt-cloud');
      await tap(t, app, onPage(S.current.actGrant));
      words.check('grant dialog', dialog(t, app));
      expect(app.calls('grant'), isEmpty);
      await tap(t, app, inDialog.last);
      final call = app.calls('grant').single;
      expect(call.key, '$plant/sys/links/mqtt-cloud');
      expect(
        call.args,
        Value.from({'path': 'wy/{site}/downstream', 'level': 'read'}),
      );
      expect(
        metaReads(app, '$plant/sys/links/mqtt-cloud'),
        greaterThan(reads),
        reason: 'the grants are read again',
      );
      await app.leave(t);
    });
  });

  testWidgets("a device's pill follows its link's state as it comes", (
    t,
  ) async {
    final app = await shown(
      t,
      selected: const SitePick(SiteNode.device, 'field-gw'),
    );
    Finder pill(String word) => find.descendant(
      of: find.byType(StatusPill),
      matching: find.text(word),
    );
    expect(pill('Offline'), findsOneWidget);
    // the link's state, live (as Links' watch writes it)
    app.put(
      (s) => s.copyWith.links(
        table: s.links.table.update(
          'field-gw',
          (l) => l.copyWith(state: LinkState.connected),
        ),
      ),
    );
    await app.settle(t);
    expect(pill('Connected'), findsOneWidget);
    await app.leave(t);
  });
}
