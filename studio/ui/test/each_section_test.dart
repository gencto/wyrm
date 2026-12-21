import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/flows/each_section.dart';
import 'package:ui/flows/flow_block_view.dart';
import 'package:ui/flows/flow_intents.dart';
import 'package:ui/indicators/app_icon.dart';

import 'frames/harness.dart';

/// The `Each` section of the flow inspector and the copy picker of an
/// instance with a list (flow-editor.md §31): each gesture names one
/// edit, and what the engine would refuse is said where it is.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  Future<List<EachEditVm>> section(WidgetTester t, EachSectionVm vm) async {
    final edits = <EachEditVm>[];
    t.view.physicalSize = const Size(360, 900);
    t.view.devicePixelRatio = 1;
    addTearDown(t.view.reset);
    await t.pumpWidget(
      frame(
        SingleChildScrollView(
          child: EachSection(vm: vm, onEdit: edits.add),
        ),
      ),
    );
    return edits;
  }

  const filled = EachSectionVm(
    on: true,
    items: [EachItemVm('edge'), EachItemVm('plant-1'), EachItemVm('hq.eu')],
    input: 'site',
    inputs: ['n', 'site'],
    maxItems: 1000,
    maxItemBytes: 128,
    mark: '{item}',
  );

  testWidgets('off: the switch and what a list does, no list', (t) async {
    final edits = await section(t, const EachSectionVm(on: false));
    expect(find.text(S.current.eachOffNote), findsOneWidget);
    expect(find.byKey(const ValueKey('each-add')), findsNothing);
    await t.tap(find.byKey(const ValueKey('each-on')));
    expect(edits, [const EachToggled(on: true)]);
  });

  testWidgets('an instance where no list is taken: the switch is off and '
      'says why', (t) async {
    final edits = await section(
      t,
      const EachSectionVm(on: false, place: EachPlaceVm.inRepeat),
    );
    expect(find.text(S.current.eachInRepeat), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('each-on')));
    expect(edits, isEmpty);
  });

  testWidgets('the list: a number per item; move, remove, type and add '
      'name the edit', (t) async {
    final edits = await section(t, filled);
    expect(find.text('3 copies'), findsOneWidget);
    for (final n in ['0', '1', '2']) {
      expect(find.text(n), findsOneWidget);
    }
    expect(find.text(S.current.eachOnNote), findsOneWidget);

    await t.tap(find.byKey(const ValueKey('each-down-0')));
    await t.tap(find.byKey(const ValueKey('each-up-2')));
    await t.tap(find.byKey(const ValueKey('each-remove-1')));
    // the first has no place above it, the last none below
    await t.tap(find.byKey(const ValueKey('each-up-0')));
    await t.tap(find.byKey(const ValueKey('each-down-2')));
    await t.enterText(find.byKey(const ValueKey('each-item-1')), 'plant-2');
    await t.enterText(
      find.byKey(const ValueKey('each-add')),
      'site-a\nsite-b',
    );
    await t.tap(find.byKey(const ValueKey('each-add-button')));
    expect(edits, [
      const EachItemMoved(0, 1),
      const EachItemMoved(2, 1),
      const EachItemRemoved(1),
      const EachItemTyped(1, 'plant-2'),
      const EachItemsAdded('site-a\nsite-b'),
    ]);
    // the box is empty again, and an empty box adds nothing
    await t.tap(find.byKey(const ValueKey('each-add-button')));
    expect(edits.length, 5);
  });

  testWidgets('a list that changed under the fields shows its items', (
    t,
  ) async {
    await section(t, filled);
    await section(
      t,
      const EachSectionVm(
        on: true,
        items: [EachItemVm('hq.eu'), EachItemVm('edge')],
      ),
    );
    final first = t.widget<TextField>(
      find.byKey(const ValueKey('each-item-0')),
    );
    expect(first.controller!.text, 'hq.eu');
    expect(find.byKey(const ValueKey('each-item-2')), findsNothing);
  });

  testWidgets('what is wrong is said under its item, its input, the list', (
    t,
  ) async {
    final edits = await section(
      t,
      const EachSectionVm(
        on: true,
        items: [
          EachItemVm('a/b', problem: EachItemProblemVm.illegal),
          EachItemVm('~x', problem: EachItemProblemVm.reserved),
          EachItemVm('', problem: EachItemProblemVm.empty),
          EachItemVm('a/b', problem: EachItemProblemVm.twice),
          EachItemVm('lab', refusal: 'no site lab'),
        ],
        input: 'fixed',
        inputs: ['n'],
        inputProblem: EachInputProblemVm.readOnly,
        maxItems: 4,
        maxItemBytes: 128,
        dangling: 2,
        refusals: ['an instance inside a copy takes no each'],
      ),
    );
    for (final said in [
      S.current.eachItemIllegal,
      S.current.eachItemReserved,
      S.current.eachItemEmpty,
      S.current.eachItemTwice,
      'no site lab',
      S.current.eachInputReadOnly('fixed'),
      S.current.eachTooMany(5, 4),
      S.current.eachDangling(2),
      'an instance inside a copy takes no each',
    ]) {
      expect(find.text(said), findsOneWidget, reason: said);
    }
    await t.tap(find.byKey(const ValueKey('each-drop-wires')));
    expect(edits, [const EachWiresRemoved()]);
  });

  testWidgets('the block: its count, the copy shown, and the picker', (
    t,
  ) async {
    final picked = <CopyPicked>[];
    Future<void> block(BlockCopiesVm copies) => t.pumpWidget(
      frame(
        Center(
          child: FlowBlockView(
            vm: FlowBlockVm(
              id: 'install',
              x: 0,
              y: 0,
              icon: AppIcon.blockCustom,
              kind: BlockKindVm.my,
              openable: true,
              copies: copies,
            ),
            onCopy: picked.add,
          ),
        ),
      ),
    );
    await block(const BlockCopiesVm(count: 3, shown: 1, item: 'plant-1'));
    expect(find.text('×3'), findsOneWidget);
    expect(find.text('1 · plant-1'), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('copy-previous-install')));
    await t.tap(find.byKey(const ValueKey('copy-next-install')));
    expect(picked, [
      const CopyPicked('install', 0),
      const CopyPicked('install', 2),
    ]);

    // the last copy has none after it; an empty list has no copy
    await block(const BlockCopiesVm(count: 3, shown: 2, item: 'hq.eu'));
    await t.tap(find.byKey(const ValueKey('copy-next-install')));
    await block(const BlockCopiesVm(count: 0));
    expect(find.text(S.current.eachNoCopies), findsOneWidget);
    await t.tap(find.byKey(const ValueKey('copy-previous-install')));
    await t.tap(find.byKey(const ValueKey('copy-next-install')));
    expect(picked.length, 2);
  });

  test('the height of a block counts the picker row', () {
    const plain = FlowBlockVm(id: 'b', x: 0, y: 0, openable: true);
    const each = FlowBlockVm(
      id: 'b',
      x: 0,
      y: 0,
      openable: true,
      copies: BlockCopiesVm(count: 2, item: 'a'),
    );
    expect(each.height - plain.height, FlowBlockVm.rowHeight);
  });
}
