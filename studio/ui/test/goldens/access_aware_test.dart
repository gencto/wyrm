import 'dart:io';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/access/my_access.dart';
import 'package:ui/history/readable_history.dart';
import 'package:ui/indicators/level_badge.dart';
import 'package:ui/models/value_changed.dart';
import 'package:ui/pages/history_screen.dart';
import 'package:ui/shell/studio_frame.dart';

import '../frames/harness.dart';

/// ADR 0062: what a viewer sees in place of the admin's screens — "My
/// access" (its roles, reach, grants and the workspaces not in its rail)
/// and History as the recorded points it reads.
MyAccess _myAccess() => const MyAccess(
  vm: MyAccessVm(
    user: 'vera',
    site: 'plant',
    roles: IListConst(['viewer']),
    max: AccessLevel.read,
    reach: IListConst([
      ReachRowVm(
        section: 'downstream',
        any: AccessLevel.read,
        all: AccessLevel.read,
      ),
      ReachRowVm(
        section: 'dataflows',
        any: AccessLevel.none,
        all: AccessLevel.none,
      ),
      ReachRowVm(
        section: 'storage',
        any: AccessLevel.read,
        all: AccessLevel.read,
      ),
      ReachRowVm(
        section: 'upstream',
        any: AccessLevel.none,
        all: AccessLevel.none,
      ),
      ReachRowVm(section: 'pub', any: AccessLevel.none, all: AccessLevel.none),
      ReachRowVm(section: 'sys', any: AccessLevel.none, all: AccessLevel.none),
    ]),
    grants: IListConst([
      MyGrantVm(key: 'wy/plant/downstream/**', level: AccessLevel.read),
      MyGrantVm(key: 'wy/plant/storage/**', level: AccessLevel.read),
    ]),
    hidden: IListConst([
      HiddenWorkspaceVm(
        tab: WorkspaceTab.links,
        section: 'sys',
        level: AccessLevel.list,
      ),
      HiddenWorkspaceVm(
        tab: WorkspaceTab.flows,
        section: 'dataflows',
        level: AccessLevel.list,
      ),
      HiddenWorkspaceVm(
        tab: WorkspaceTab.sites,
        section: 'sys',
        level: AccessLevel.list,
      ),
      HiddenWorkspaceVm(
        tab: WorkspaceTab.assistant,
        section: 'sys',
        level: AccessLevel.list,
      ),
      HiddenWorkspaceVm(
        tab: WorkspaceTab.system,
        section: 'sys',
        level: AccessLevel.list,
      ),
    ]),
  ),
);

HistoryScreen _readable() => HistoryScreen(
  vm: HistoryScreenVm(
    groups: const [],
    span: HistorySpan.hour,
    picked: ToggleVm(
      selected: const ISetConst({}),
      onToggle: (_, {required on}) {},
    ),
    readable: const ReadableHistoryVm(
      site: 'plant',
      points: IListConst([
        ReadablePointVm(
          key: 'wy/plant/downstream/modbus/plc1/temp',
          path: 'downstream/modbus/plc1/temp',
        ),
        ReadablePointVm(
          key: 'wy/plant/downstream/modbus/plc1/pressure',
          path: 'downstream/modbus/plc1/pressure',
        ),
        ReadablePointVm(
          key: 'wy/plant/storage/setpoints/boiler',
          path: 'storage/setpoints/boiler',
        ),
      ]),
    ),
  ),
  onGroup: (_) {},
  onSpan: (_) {},
  onPick: (_) {},
  onAct: (_) {},
  onTrendWindow: (_, _) {},
  onTrendToggle: (_) {},
  onTrendReset: () {},
  onPanelWidth: (_, _) {},
);

void main() {
  if (!Platform.isMacOS) {
    test('goldens', () {}, skip: 'goldens are compared on macOS');
    return;
  }
  setUpAll(() => S.load(const Locale('en')));

  for (final (name, widget) in [
    ('my_access', _myAccess),
    ('readable_history', _readable),
  ]) {
    testWidgets(name, (tester) async {
      tester.view.physicalSize = const Size(1364, 940);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(frame(widget()));
      await tester.pump(const Duration(milliseconds: 300));
      await expectLater(
        find.byType(MaterialApp),
        matchesGoldenFile('$name.png'),
      );
    });
  }
}
