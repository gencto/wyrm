import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/charts/site_map.dart';
import 'package:ui/pages/sites_page.dart';

import 'frames/harness.dart';
import 'frames/sites.dart';

/// The inspector of a platform link (ADR 0074) hands every ask to the
/// composer: a new upstream, an action of one of them by its node's name,
/// a grant (saying when the link also takes commands). It gives nothing
/// by itself.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  const mqtt = SiteRef(SiteNodeKind.output, 'mqtt-cloud');

  Future<List<OutputAsk>> show(WidgetTester t, SiteOutputData output) async {
    t.view.physicalSize = const Size(1364, 1400);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    final asks = <OutputAsk>[];
    final base = sitesOutputs(picked: mqtt, output: output);
    await t.pumpWidget(
      frame(
        SitesPage(
          vm: base.vm,
          onNode: base.onNode,
          onConnect: base.onConnect,
          onToken: base.onToken,
          onGo: base.onGo,
          onDeauthorize: base.onDeauthorize,
          onApprove: base.onApprove,
          onReject: base.onReject,
          onOutput: asks.add,
        ),
      ),
    );
    await t.pump();
    return asks;
  }

  testWidgets('an upstream action names the upstream and the action', (
    t,
  ) async {
    final asks = await show(t, mqttPicked());
    await t.tap(find.text('Test connection').last);
    await t.tap(find.text('Remove').first);
    expect(asks, const [
      OutputAskAction('mqtt-cloud', 'backup', 'test_connection'),
      OutputAskAction(
        'mqtt-cloud',
        'factory-cloud-broker-eu-west-1-primary-production-uns',
        'remove',
      ),
    ]);
  });

  testWidgets('Add upstream and Grant access are asks too; a Home Assistant '
      'grant says it takes commands', (t) async {
    final asks = await show(
      t,
      mqttPicked(granted: false, commands: true, upstreams: []),
    );
    expect(find.text(S.current.outputNoUpstreams), findsOneWidget);
    expect(
      find.textContaining(S.current.outputCommandsNeedWrite),
      findsOneWidget,
    );
    await t.tap(find.text('Add Home Assistant upstream'));
    await t.tap(find.text(S.current.actGrant));
    expect(asks, const [
      OutputAskAdd('mqtt-cloud'),
      OutputAskGrant('mqtt-cloud', commands: true),
    ]);
  });

  testWidgets('an action the user may not run is off and asks nothing', (
    t,
  ) async {
    final asks = await show(t, mqttPicked(upstreams: lockedUpstreams));
    await t.tap(find.text('Remove'), warnIfMissed: false);
    expect(asks, isEmpty);
  });

  testWidgets('a link with grants says what it may read, and no warning', (
    t,
  ) async {
    await show(t, mqttPicked());
    expect(find.text('read on wy/{site}/downstream'), findsOneWidget);
    expect(find.textContaining(S.current.outputReadsNothing), findsNothing);
  });
}
