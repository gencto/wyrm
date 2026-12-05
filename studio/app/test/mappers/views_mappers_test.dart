// The views lab's and the preview's state (business) as they draw it (ui).
import 'package:app/mappers/views_mappers.dart';
import 'package:business/wyrm/views/view_shell.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/view_alarm_level.dart';
import 'package:models/view_check.dart';
import 'package:models/view_check_level.dart';
import 'package:ui/models/tone.dart';
import 'package:ui/views/view_style.dart';

void main() {
  final shell = ViewShell(
    title: 'Plant · demo',
    items: [
      const ViewNavEntry(label: 'Overview', link: 'overview', selected: true),
      ViewNavEntry(
        label: 'BACnet devices',
        children: [
          const ViewNavEntry(
            label: 'd1',
            link: 'device?device=wy%2Fplant%2Fd1',
            badge: ViewBadge(count: 2, worst: ViewAlarmLevel.bad),
          ),
        ].lock,
      ),
    ].lock,
    crumbs: ['Overview'].lock,
    alarms: 2,
    alarmText: 'wy/plant/d1/temp',
    rotation: 2,
    rotationAt: 1,
  );

  test('the shell keeps the time to the minute', () {
    final a = shell.vm(DateTime(2026, 12, 2, 14, 25, 7, 300));
    final b = shell.vm(DateTime(2026, 12, 2, 14, 25, 59));

    expect(a.clock, DateTime(2026, 12, 2, 14, 25));
    expect(a, b);
    expect(shell.vm(DateTime(2026, 12, 2, 14, 26)), isNot(a));
  });

  test('a menu entry: its link, its group and its badge', () {
    final vm = shell.vm(DateTime(2026, 12, 2));

    expect(vm.title, 'Plant · demo');
    expect(vm.items.first.id, 'overview');
    expect(vm.items.first.selected, isTrue);
    final group = vm.items[1];
    expect(group.id, '');
    expect(group.label, 'BACnet devices');
    final d1 = group.children.single;
    expect(d1.id, 'device?device=wy%2Fplant%2Fd1');
    expect(d1.badge, 2);
    expect(d1.badgeState, ViewState.alarm);
    expect(vm.crumbs, ['Overview']);
    expect((vm.alarms, vm.rotation, vm.rotationAt), (2, 2, 1));
  });

  test('a badge of warnings only is drawn as a warning', () {
    expect(
      const ViewNavEntry(
        label: 'x',
        link: 'x',
        badge: ViewBadge(count: 1),
      ).vm.badgeState,
      ViewState.warn,
    );
  });

  test('a line of the checks: its mark and where it is', () {
    const part = ViewCheck(level: ViewCheckLevel.warn, text: 'T', part: 'p');
    const key = ViewCheck(level: ViewCheckLevel.bad, text: 'K', key: 'wy/k');
    const plain = ViewCheck(level: ViewCheckLevel.ok, text: 'ok');

    expect((part.vm.tone, part.vm.where), (Tone.warn, 'p'));
    expect((key.vm.tone, key.vm.where), (Tone.bad, 'wy/k'));
    expect((plain.vm.tone, plain.vm.where), (Tone.good, ''));
  });
}
