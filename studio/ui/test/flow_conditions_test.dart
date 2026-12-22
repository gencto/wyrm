import 'package:flutter_test/flutter_test.dart';
import 'package:localization/localization.dart';
import 'package:material_ui/material_ui.dart';
import 'package:ui/flows/columns_field.dart';
import 'package:ui/flows/condition_builder.dart';
import 'package:ui/flows/condition_words.dart';
import 'package:ui/flows/field_inspector.dart';
import 'package:ui/flows/flow_intents.dart';
import 'package:ui/flows/row_value.dart';

import 'frames/harness.dart';

/// The condition builder and the column picker of the table blocks
/// (flow-editor.md §29, §30): what each gesture hands on, typed.
void main() {
  setUpAll(() => S.load(const Locale('en')));

  const lt = OperatorRef(ConditionOp.lt);
  const gt = OperatorRef(ConditionOp.gt);
  const between = OperatorRef(ConditionOp.between);
  const oneOf = OperatorRef(ConditionOp.oneOf);
  const truthy = OperatorRef(ConditionOp.isTrue);
  const startsWith = OperatorRef(ConditionOp.startsWith);
  const ops = [
    OperatorVm(lt),
    OperatorVm(gt),
    OperatorVm(between, takes: ConditionTakes.pair),
    OperatorVm(startsWith),
    OperatorVm(truthy, takes: ConditionTakes.nothing),
    OperatorVm(oneOf, takes: ConditionTakes.list),
  ];

  ConditionBuilderVm vmOf(
    List<ConditionItemVm> items, {
    List<String> columns = const [],
    String? expr = '',
    int maxInItems = 256,
  }) => ConditionBuilderVm(
    id: 'f',
    maxConditions: 32,
    maxInItems: maxInItems,
    items: items,
    columns: columns,
    operators: ops,
    matchChoices: ConditionMatch.values,
    match: const CompanionVm(
      row: 3,
      value: ConditionMatch.all,
      choices: ConditionMatch.values,
    ),
    mode: const CompanionVm(
      row: 4,
      value: PassMode.keep,
      choices: PassMode.values,
    ),
    expr: expr,
    exprRow: expr == null ? null : 5,
  );

  ConditionVm cond(
    String column,
    OperatorRef op, {
    String value = '',
    List<String> items = const [],
    String low = '',
    String high = '',
    ConditionProblem? problem,
    bool bound = false,
    List<OperatorVm> operators = const [],
  }) => ConditionVm(
    column: column,
    op: op,
    value: value,
    items: items,
    low: low,
    high: high,
    problem: problem,
    operators: operators,
    portRow: 2,
    port: 'value.0',
    portOn: bound,
    bound: bound,
    live: bound ? '7' : '',
  );

  ConditionEdit edit(
    String column,
    OperatorRef? op,
    ConditionValueEdit value, {
    int? from,
  }) => ConditionEdit(from: from, column: column, op: op, value: value);

  Finder key(String k) => find.byKey(ValueKey('cond-f-$k'));

  late List<List<ConditionItemEdit>> handed;
  late List<RowTyped> typed;
  late List<RowPinned> pinned;

  Future<void> show(WidgetTester tester, ConditionBuilderVm vm) async {
    handed = [];
    typed = [];
    pinned = [];
    tester.view.physicalSize = const Size(420, 4200);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      frame(
        SingleChildScrollView(
          child: ConditionBuilder(
            vm: vm,
            decoration: const BoxDecoration(),
            onChanged: handed.add,
            onTyped: typed.add,
            onPin: pinned.add,
          ),
        ),
      ),
    );
    await tester.pump(const Duration(milliseconds: 300));
  }

  Future<void> pick(WidgetTester tester, String drop, String label) async {
    await tester.tap(key(drop));
    await tester.pumpAndSettle();
    await tester.tap(find.text(label).last);
    await tester.pumpAndSettle();
  }

  group('the condition builder', () {
    testWidgets('no condition yet says that every row passes', (tester) async {
      await show(tester, vmOf(const []));
      expect(key('empty'), findsOneWidget);
      expect(find.text('No conditions: every row passes'), findsOneWidget);
    });

    testWidgets('a new condition is handed on once it names a column and an '
        'operator, never an empty one', (tester) async {
      await show(tester, vmOf(const []));
      await tester.tap(key('add'));
      await tester.pump();
      expect(handed, isEmpty, reason: 'the engine refuses an empty condition');
      expect(key('0.column'), findsOneWidget);

      await tester.enterText(key('0.column'), 'n');
      await tester.pump();
      // The first operator of the list stands there from the start.
      expect(handed.single, [
        ConditionOneEdit(edit('n', lt, const ConditionTextEdit(''))),
      ]);

      await tester.enterText(key('0.value'), '10');
      await tester.pump();
      expect(handed.last, [
        ConditionOneEdit(edit('n', lt, const ConditionTextEdit('10'), from: 0)),
      ]);
    });

    testWidgets('a removed condition is gone; the others keep the numbers '
        'they had', (tester) async {
      await show(
        tester,
        vmOf([
          ConditionOneVm(cond('a', lt, value: '1')),
          ConditionOneVm(cond('b', gt, value: '2')),
          ConditionOneVm(cond('c', lt, value: '3')),
        ]),
      );
      await tester.tap(key('0.remove'));
      await tester.pump();
      expect(handed.single, [
        ConditionOneEdit(edit('b', gt, const ConditionTextEdit('2'), from: 1)),
        ConditionOneEdit(edit('c', lt, const ConditionTextEdit('3'), from: 2)),
      ]);
      // The next change is made from the list as it now is.
      await tester.tap(key('0.remove'));
      await tester.pump();
      expect(handed.last, [
        ConditionOneEdit(edit('c', lt, const ConditionTextEdit('3'), from: 1)),
      ]);
    });

    testWidgets('a condition moves up and down', (tester) async {
      await show(
        tester,
        vmOf([
          ConditionOneVm(cond('a', lt, value: '1')),
          ConditionOneVm(cond('b', gt, value: '2')),
        ]),
      );
      await tester.tap(key('1.up'));
      await tester.pump();
      expect(handed.single, [
        ConditionOneEdit(edit('b', gt, const ConditionTextEdit('2'), from: 1)),
        ConditionOneEdit(edit('a', lt, const ConditionTextEdit('1'), from: 0)),
      ]);
      await tester.tap(key('0.down'));
      await tester.pump();
      expect(handed.last, [
        ConditionOneEdit(edit('a', lt, const ConditionTextEdit('1'), from: 1)),
        ConditionOneEdit(edit('b', gt, const ConditionTextEdit('2'), from: 0)),
      ]);
    });

    testWidgets('a group: added, joined, its condition removed, removed', (
      tester,
    ) async {
      await show(tester, vmOf([ConditionOneVm(cond('a', lt, value: '1'))]));
      await tester.tap(key('add-group'));
      await tester.pump();
      expect(handed, isEmpty, reason: 'its one condition is not finished');
      await tester.enterText(key('1.0.column'), 'name');
      await tester.pump();
      final a = ConditionOneEdit(
        edit('a', lt, const ConditionTextEdit('1'), from: 0),
      );
      expect(handed.single, [
        a,
        ConditionGroupEdit(ConditionMatch.any, [
          edit('name', lt, const ConditionTextEdit('')),
        ]),
      ]);

      await pick(tester, '1.match', 'Match all');
      expect(handed.last, [
        a,
        ConditionGroupEdit(ConditionMatch.all, [
          edit('name', lt, const ConditionTextEdit(''), from: 1),
        ]),
      ]);

      // A second one in the group, then the first removed.
      await tester.tap(key('1.add'));
      await tester.pump();
      await tester.enterText(key('1.1.column'), 'ok');
      await tester.pump();
      await tester.tap(key('1.0.remove'));
      await tester.pump();
      expect(handed.last, [
        a,
        ConditionGroupEdit(ConditionMatch.all, [
          edit('ok', lt, const ConditionTextEdit(''), from: 2),
        ]),
      ]);

      await tester.tap(key('1.remove'));
      await tester.pump();
      expect(handed.last, [a]);
    });

    testWidgets('the operator sets the form of the value: none, one, a list '
        'of chips, two ends', (tester) async {
      await show(tester, vmOf([ConditionOneVm(cond('n', lt, value: '10'))]));
      expect(key('0.value'), findsOneWidget);

      await pick(tester, '0.op', 'is true');
      expect(key('0.value'), findsNothing);
      expect(handed.last.single, isA<ConditionOneEdit>());
      expect(
        (handed.last.single as ConditionOneEdit).condition.op,
        truthy,
      );

      await pick(tester, '0.op', 'between');
      await tester.enterText(key('0.low'), '1');
      await tester.enterText(key('0.high'), '5');
      await tester.pump();
      expect(handed.last, [
        ConditionOneEdit(
          edit('n', between, const ConditionPairEdit('1', '5'), from: 0),
        ),
      ]);

      await pick(tester, '0.op', 'is one of');
      // An item is added with Enter, so it may hold a comma.
      await tester.enterText(key('0.item'), 'a, b');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      await tester.enterText(key('0.item'), 'c');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      expect(handed.last, [
        ConditionOneEdit(
          edit('n', oneOf, const ConditionItemsEdit(['a, b', 'c']), from: 0),
        ),
      ]);
      await tester.tap(key('0.item-0.remove'));
      await tester.pump();
      expect(handed.last, [
        ConditionOneEdit(
          edit('n', oneOf, const ConditionItemsEdit(['c']), from: 0),
        ),
      ]);
    });

    testWidgets('a list takes no more items than the engine does', (
      tester,
    ) async {
      await show(
        tester,
        vmOf(
          [
            ConditionOneVm(cond('n', oneOf, items: ['a', 'b'])),
          ],
          maxInItems: 2,
        ),
      );
      await tester.enterText(key('0.item'), 'c');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      expect(handed, isEmpty);
      expect(key('0.long'), findsOneWidget);
      expect(find.text('The list takes at most 2 items'), findsOneWidget);
    });

    testWidgets('a pair that is none is said', (tester) async {
      await show(
        tester,
        vmOf([
          ConditionOneVm(
            cond(
              'n',
              between,
              low: '1,2,3',
              problem: ConditionProblem.pair,
            ),
          ),
        ]),
      );
      expect(key('0.problem'), findsOneWidget);
      expect(
        find.text('Between takes two numbers. The broker refuses this value.'),
        findsOneWidget,
      );
    });

    testWidgets('a bound value shows what the wire brings, and its port '
        'cannot be taken off the block', (tester) async {
      await show(
        tester,
        vmOf([ConditionOneVm(cond('n', lt, value: '10', bound: true))]),
      );
      expect(key('0.value'), findsNothing);
      expect(find.text('7'), findsOneWidget);
      await tester.tap(key('0.port'), warnIfMissed: false);
      expect(pinned, isEmpty);
    });

    testWidgets('the port button of a value puts its port on the block', (
      tester,
    ) async {
      await show(tester, vmOf([ConditionOneVm(cond('n', lt, value: '10'))]));
      await tester.tap(key('0.port'));
      expect(pinned.single.row, 2);
      expect(pinned.single.on, isTrue);
    });

    testWidgets('an operator that does not suit the column stays in the '
        'menu, and is said', (tester) async {
      await show(
        tester,
        vmOf([
          ConditionOneVm(
            cond(
              'n',
              startsWith,
              value: '1',
              operators: const [
                OperatorVm(lt),
                OperatorVm(gt),
                OperatorVm(startsWith, suits: false),
              ],
            ),
          ),
        ]),
      );
      expect(
        find.text('starts with (does not suit this column)'),
        findsOneWidget,
      );
      await tester.tap(key('0.op'));
      await tester.pumpAndSettle();
      expect(find.text('<'), findsWidgets);
      expect(find.text('is true'), findsNothing, reason: 'narrowed');
    });

    testWidgets('an operator this Studio has no words for shows by its '
        'name and is kept', (tester) async {
      const near = OperatorRef.named('near');
      await show(
        tester,
        vmOf([
          ConditionOneVm(
            cond('n', near, value: '1'),
          ),
          ConditionOneVm(cond('b', lt, value: '2')),
        ]),
      );
      expect(find.text('near'), findsOneWidget);
      await tester.tap(key('1.remove'));
      await tester.pump();
      expect(handed.single, [
        ConditionOneEdit(
          edit('n', near, const ConditionTextEdit('1'), from: 0),
        ),
      ]);
    });

    testWidgets('at 32 conditions no more is added, and why is said', (
      tester,
    ) async {
      await show(
        tester,
        vmOf([
          for (var i = 0; i < 31; i++)
            ConditionOneVm(cond('c$i', lt, value: '$i')),
        ]),
      );
      expect(key('max'), findsNothing);
      await tester.tap(key('add'));
      await tester.pump();
      expect(key('max'), findsOneWidget);
      expect(find.text('At most 32 conditions'), findsOneWidget);
      await tester.tap(key('add'), warnIfMissed: false);
      await tester.tap(key('add-group'), warnIfMissed: false);
      await tester.pump();
      expect(key('32.column'), findsNothing);
      expect(key('31.column'), findsOneWidget);
    });

    testWidgets('how they join and what happens to the rows are typed '
        'choices', (tester) async {
      await show(tester, vmOf(const []));
      await pick(tester, 'match', 'Match any');
      await pick(tester, 'mode', 'Remove them');
      expect(typed, [
        const RowTyped.value(3, RowMatch(ConditionMatch.any)),
        const RowTyped.value(4, RowMode(PassMode.remove)),
      ]);
    });

    testWidgets('Advanced: the expression instead of the conditions, and '
        'back only after a question', (tester) async {
      await show(tester, vmOf([ConditionOneVm(cond('n', lt, value: '10'))]));
      await tester.tap(key('advanced'));
      await tester.pump();
      expect(key('0.value'), findsNothing);
      expect(key('match'), findsNothing, reason: 'the expression joins');
      expect(key('mode'), findsOneWidget);
      await tester.enterText(key('expr'), 'row.n > 3');
      expect(typed.last, const RowTyped(5, 'row.n > 3'));

      await tester.tap(key('back'));
      await tester.pumpAndSettle();
      expect(find.text('Go back to conditions?'), findsOneWidget);
      await tester.tap(find.text('Remove the expression'));
      await tester.pumpAndSettle();
      expect(typed.last, const RowTyped(5, ''));
      expect(key('0.value'), findsOneWidget);
    });

    testWidgets('a block with an expression opens in Advanced; one without '
        'the parameter has no Advanced', (tester) async {
      await show(tester, vmOf(const [], expr: 'row.n > 3'));
      expect(key('expr'), findsOneWidget);
      await show(tester, vmOf(const [], expr: null));
      expect(key('advanced'), findsNothing);
    });

    testWidgets('a column is picked from the live table, or typed', (
      tester,
    ) async {
      await show(tester, vmOf(const [], columns: ['n', 'name']));
      await tester.tap(key('add'));
      await tester.pump();
      expect(key('0.column'), findsNothing, reason: 'a field with a menu');
      expect(find.byKey(const ValueKey('cond-col-f-0')), findsOneWidget);
    });
  });

  group('the column picker', () {
    late List<List<String>> picked;

    Future<void> columns(
      WidgetTester tester,
      List<String> selected, {
      List<String> choices = const [],
    }) async {
      picked = [];
      tester.view.physicalSize = const Size(420, 900);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(
        frame(
          ColumnsField(
            vm: ColumnsFieldVm(id: 'c', selected: selected, choices: choices),
            decoration: const BoxDecoration(),
            onChanged: picked.add,
          ),
        ),
      );
      await tester.pump(const Duration(milliseconds: 300));
    }

    Finder at(String k) => find.byKey(ValueKey('columns-c-$k'));

    testWidgets('a column of the live table is added from the menu', (
      tester,
    ) async {
      await columns(tester, ['n'], choices: ['n', 'name', 'ok']);
      expect(at('typed'), findsNothing);
      await tester.tap(at('add'));
      await tester.pumpAndSettle();
      expect(find.text('n'), findsOneWidget, reason: 'picked ones are out');
      await tester.tap(find.text('ok').last);
      await tester.pumpAndSettle();
      expect(picked.single, ['n', 'ok']);
    });

    testWidgets('no table known: a name is typed, as it is, with its spaces '
        'and commas', (tester) async {
      await columns(tester, ['n']);
      expect(at('add'), findsNothing);
      await tester.enterText(at('typed'), ' Flow rate, m3/h ');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pump();
      expect(picked.single, ['n', 'Flow rate, m3/h']);
    });

    testWidgets('a column is removed and moved', (tester) async {
      await columns(tester, ['a', 'b c', 'd,e']);
      await tester.tap(at('1-remove'));
      expect(picked.last, ['a', 'd,e']);
      await tester.tap(at('2-up'));
      expect(picked.last, ['a', 'd,e', 'b c']);
      await tester.tap(at('0-down'));
      expect(picked.last, ['b c', 'a', 'd,e']);
    });

    testWidgets('a name that is there is not added twice', (tester) async {
      await columns(tester, ['n']);
      await tester.enterText(at('typed'), 'n');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      expect(picked, isEmpty);
    });
  });

  group('in the inspector', () {
    testWidgets('the columns of a row are handed on as a list of names, the '
        'conditions as typed items', (tester) async {
      final typed = <RowTyped>[];
      tester.view.physicalSize = const Size(420, 1200);
      tester.view.devicePixelRatio = 1;
      addTearDown(tester.view.reset);
      await tester.pumpWidget(
        frame(
          SizedBox(
            width: 340,
            child: FieldInspector(
              rows: [
                const InspectorRowVm(
                  id: 'columns',
                  name: 'Columns',
                  engine: 'columns',
                  editor: FieldEditorVm.columns,
                  columns: ColumnsFieldVm(
                    id: 'columns',
                    selected: ['a', 'b, c'],
                  ),
                  pinned: false,
                ),
                InspectorRowVm(
                  id: 'conditions',
                  name: 'Conditions',
                  engine: 'conditions',
                  editor: FieldEditorVm.conditions,
                  conditions: vmOf([
                    ConditionOneVm(cond('a', lt, value: '1')),
                    ConditionOneVm(cond('b', gt, value: '2')),
                  ]),
                  pinned: false,
                ),
              ],
              onChanged: typed.add,
              onUnbind: (_) {},
              onBind: (_) {},
              onProblem: (_) {},
            ),
          ),
        ),
      );
      await tester.pump(const Duration(milliseconds: 300));
      await tester.tap(find.byKey(const ValueKey('columns-columns-0-remove')));
      expect(typed.single, const RowTyped.value(0, RowColumns(['b, c'])));
      await tester.ensureVisible(key('0.remove'));
      await tester.tap(key('0.remove'));
      expect(
        typed.last,
        RowTyped.value(
          1,
          RowConditions([
            ConditionOneEdit(
              edit('b', gt, const ConditionTextEdit('2'), from: 1),
            ),
          ]),
        ),
      );
    });
  });
}
