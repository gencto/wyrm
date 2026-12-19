import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/charts/site_map.dart';
import 'package:ui/models/link_run_mode.dart';
import 'package:ui/pages/link_install_page.dart';
import 'package:ui/pages/sites_page.dart';

import '../frames/harness.dart';
import '../frames/sites.dart';

/// A platform link on Sites (ADR 0074): an ordinary output, its upstreams
/// in the inspector (a long name cut in the middle, an error over lines,
/// the actions of each node wrapping), what it may read; the warning of a
/// link that reads nothing, with the Home Assistant sentence; and the
/// result of Add a link that leads to the grant.
void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }
  setUpAll(() => S.load(const Locale('en')));

  Future<void> shoot(
    WidgetTester tester,
    Widget page,
    Size size,
    String file,
  ) async {
    tester.view.physicalSize = size;
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(frame(page));
    await tester.runAsync(
      () => Future<void>.delayed(const Duration(milliseconds: 50)),
    );
    await tester.pump(const Duration(milliseconds: 300));
    expect(tester.takeException(), isNull, reason: 'no overflow');
    await expectLater(find.byType(MaterialApp), matchesGoldenFile(file));
  }

  const mqtt = SiteRef(SiteNodeKind.output, 'mqtt-cloud');

  testWidgets('a platform link picked: its upstreams and its grant', (
    tester,
  ) async {
    await shoot(
      tester,
      sitesOutputs(picked: mqtt),
      const Size(1364, 940),
      'sites_platform.png',
    );
  });

  testWidgets('narrow: the cards keep inside the inspector', (tester) async {
    await shoot(
      tester,
      sitesOutputs(picked: mqtt),
      const Size(1024, 900),
      'sites_platform_narrow.png',
    );
  });

  testWidgets('Home Assistant with no grant reads nothing, and no upstream '
      'yet', (tester) async {
    await shoot(
      tester,
      sitesOutputs(
        picked: mqtt,
        output: mqttPicked(granted: false, commands: true, upstreams: []),
      ),
      const Size(1364, 940),
      'sites_platform_no_grant.png',
    );
  });

  testWidgets('a long link id, no title, at a narrow width', (tester) async {
    const link = 'uplink-homeassistant-building-7-north-wing-roof-plant';
    await shoot(
      tester,
      sitesOutputs(
        picked: const SiteRef(SiteNodeKind.output, link),
        output: mqttPicked(
          link: link,
          title: '',
          granted: false,
          commands: true,
        ),
      ),
      const Size(1024, 1300),
      'sites_platform_long_link.png',
    );
  });

  testWidgets('Add a link, result: the platform link leads to its grant', (
    tester,
  ) async {
    await shoot(
      tester,
      const LinkInstallPage(
        vm: LinkInstallVm(
          site: 'plant',
          from: InstallFrom.official,
          steps: [
            InstallStepKey.choose,
            InstallStepKey.check,
            InstallStepKey.run,
            InstallStepKey.result,
          ],
          step: InstallStepKey.result,
          broker: 'plant',
          mode: LinkRunMode.embedded,
          name: 'home-assistant',
          result: InstallResult.done,
          readsByGrant: true,
          commandsByGrant: true,
          offersGrant: true,
        ),
        onClose: _nothing,
        onGrant: _nothing,
      ),
      const Size(1364, 900),
      'install_platform_result.png',
    );
  });
}

void _nothing() {}
