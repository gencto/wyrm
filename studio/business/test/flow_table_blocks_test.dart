import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/enter_block_action.dart';
import 'package:business/redux/flow_editor/actions/load_flow_action.dart';
import 'package:business/redux/flow_editor/actions/pick_columns_action.dart';
import 'package:business/redux/flow_editor/actions/run_block_action.dart';
import 'package:business/redux/flow_editor/actions/select_blocks_action.dart';
import 'package:business/redux/flow_editor/actions/set_conditions_action.dart';
import 'package:business/redux/flow_editor/actions/type_field_action.dart';
import 'package:business/redux/flow_editor/models/flow_editor_state.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/site/models/site_state.dart';
import 'package:business/wyrm/decode/node_type.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:business/wyrm/flow_view/block_view.dart';
import 'package:business/wyrm/flow_view/flow_view.dart';
import 'package:business/wyrm/flow_view/inspector_view.dart';
import 'package:business/wyrm/mappers/table_blocks.dart';
import 'package:business/wyrm/mappers/values.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/block_nature.dart';
import 'package:models/cond_match.dart';
import 'package:models/cond_op.dart';
import 'package:models/field_id.dart';
import 'package:models/filter_mode.dart';
import 'package:models/flow_block.dart';
import 'package:models/grant.dart';
import 'package:models/hint_editor.dart';
import 'package:models/json_value.dart';
import 'package:models/live_value.dart';
import 'package:models/node_type.dart';
import 'package:models/port_role.dart';
import 'package:models/value_kind.dart';
import 'package:wyrm_client/wyrm_client.dart' hide Grant;

import 'support/block_types.dart';
import 'support/catalog_0246.dart';
import 'support/fake_wyrm.dart';

// The table blocks of spec 06 0.2.46 (ADR 0077) in the editor: trigger
// ports, the table editors and their variable, the condition builder and
// the column pickers, on the catalog a broker with them answers.

final Map<String, NodeType> types = {
  for (final t in catalog0246())
    t['type']! as String: nodeTypeOf(Value.from(t)).orWarn('test')!,
};

/// A flow with a table variable, a table editor of it, a filter of its
/// table and a counter.
Map<String, Object?> flowDef({
  bool fedTable = false,
  List<Object?>? filter,
}) => {
  'id': 'tbl',
  'version': 1,
  'nodes': {
    'src': {'type': 'const', 'value': 1},
    'rows': {'type': 'table'},
    'edit': {
      'type': 'table_edit_rows',
      'table': 'rows',
      'cells': {'state': 'done'},
      'conditions': [
        {'column': 'n', 'op': 'gt', 'value': 3},
        {
          'match': 'any',
          'conditions': [
            {'column': 'name', 'op': 'starts_with', 'value': 'a'},
            {'column': 'ok', 'op': 'is_true'},
          ],
        },
      ],
    },
    'f': {
      'type': 'table_filter',
      'conditions':
          filter ??
          [
            {'column': 'n', 'op': 'lt', 'value': 10},
          ],
    },
    'c': {'type': 'counter'},
    'sel': {'type': 'table_select_columns'},
    'tr': {'type': 'table_transpose'},
    'r': {'type': 'run'},
    'sh': {'type': 'sample_and_hold'},
    'join': {
      'type': 'table_join',
      'rename': [
        {'from': 'n', 'to': 'right_n'},
      ],
    },
    'app': {'type': 'table_append'},
    'roll': {'type': 'table_rollup'},
    'orphan': {'type': 'table_remove_rows', 'table': 'nope'},
    'bad': {'type': 'table_remove_rows', 'table': 'c'},
  },
  'edges': [
    ['rows.out', 'f.in'],
    ['src.out', 'f.value.0'],
    if (fedTable) ['src.out', 'rows.in'],
  ],
};

final IList<NodeType> catalog = nodeTypesOf(
  Value.from(catalog0246()),
  where: 'test',
).lock;

LiveValue live(Object? x) =>
    LiveValue(time: DateTime.utc(2026), value: plainValueOf(x));

/// A table of the columns `n` (numbers), `name` (texts) and `ok` (bools).
final LiveValue people = live({
  'columns': ['n', 'name', 'ok'],
  'rows': [
    [1, 'a', true],
    [2, 'b', false],
  ],
});

AppState stateOf({
  bool fedTable = false,
  String? selected,
  Map<String, LiveValue> ports = const {},
  List<Map<String, Object?>>? types,
  List<Object?>? filter,
}) => AppState.initial().copyWith(
  site: SiteState(
    name: 'plant',
    max: Perm.config,
    grants: [const Grant(key: 'wy/plant/**', level: Perm.config)].lock,
  ),
  flowEditor: FlowEditorState(
    flowId: 'tbl',
    draft: flowDraftOf(
      'tbl',
      Value.from(flowDef(fedTable: fedTable, filter: filter)),
    ),
    deployed: flowDraftOf(
      'tbl',
      Value.from(flowDef(fedTable: fedTable, filter: filter)),
    ),
    types: types == null
        ? catalog
        : nodeTypesOf(Value.from(types), where: 'test').lock,
    version: 1,
    selectedBlock: selected,
    ports: ports.lock,
  ),
);

FlowView viewOf(AppState s) => flowViewOf(s, const Waiting.none(), 'tbl');

BlockView blockOf(FlowView v, String id) =>
    v.blocks.firstWhere((b) => b.id == id);

void main() {
  group('the catalog of spec 06 0.2.46', () {
    test('kinds, roles and the hints of the table editors', () {
      final edit = types['table_edit_rows']!;
      expect(edit.nature, BlockNature.trigger);
      expect(edit.roles['trigger'], PortRole.trigger);
      expect(edit.roles['ok'], PortRole.event);
      expect(types['counter']!.nature, BlockNature.mixed);
      expect(types['counter']!.roles['reset'], PortRole.trigger);
      expect(types['table_filter']!.nature, BlockNature.binding);

      final table = edit.params.firstWhere((p) => p.name == 'table');
      expect(table.hint?.editor, HintEditor.nodeRef);
      expect(table.hint?.ofType, 'table');
      final cells = edit.params.firstWhere((p) => p.name == 'cells');
      expect(cells.keysHint?.editor, HintEditor.column);
      expect(cells.keysHint?.of, 'table');
      expect(isCellMap(cells), isTrue);
      expect(edit.dynInMore.single.index, isTrue);
      expect(edit.dynInMore.single.prefix, 'value.');

      final conds = types['table_filter']!.params.firstWhere(
        (p) => p.name == 'conditions',
      );
      expect(isConditions(conds), isTrue);
      final op = conds.items.firstWhere((i) => i.key == condOpKey);
      expect(op.groups[ValueKind.flag], ['is_true', 'is_false']);
      expect(op.noValue, contains('is_empty'));
      final column = conds.items.firstWhere((i) => i.key == condColumnKey);
      expect((column.hint?.editor, column.hint?.of), (HintEditor.column, 'in'));
    });
  });

  group('conditions', () {
    final ops = types['table_filter']!.params
        .firstWhere((p) => p.name == 'conditions')
        .items;

    final op = ops.firstWhere((i) => i.key == condOpKey);
    CondEdit edit(
      String column,
      CondOp o,
      CondValueEdit value, {
      int? from,
    }) => CondEdit(
      from: from,
      column: column,
      op: CondOperator.of(o),
      value: value,
    );

    test('a value is typed by its operator; none for an operator without', () {
      final typed = conditionsOfEdits(
        [
          CondOneEdit(edit('n', CondOp.gt, const CondTextEdit('3'))),
          CondOneEdit(edit('name', CondOp.equals, const CondTextEdit('5'))),
          CondOneEdit(edit('ok', CondOp.isTrue, const CondTextEdit('x'))),
          CondOneEdit(edit('n', CondOp.between, const CondPairEdit('1', ' 5'))),
          CondGroupEdit(
            CondMatch.all,
            [
              edit(
                ' a ',
                CondOp.oneOf,
                CondItemsEdit(['x', 'y,z'].lock),
              ),
            ].lock,
          ),
        ].lock,
        null,
        op,
      );
      expect(typed.value.raw, [
        {'column': 'n', 'op': 'gt', 'value': 3},
        {'column': 'name', 'op': 'equals', 'value': '5'},
        {'column': 'ok', 'op': 'is_true'},
        {
          'column': 'n',
          'op': 'between',
          'value': [1, 5],
        },
        {
          'match': 'all',
          'conditions': [
            {
              'column': 'a',
              'op': 'in',
              'value': ['x', 'y,z'],
            },
          ],
        },
      ]);
    });

    test('a value that was not edited stays as the config holds it', () {
      // Each condition as the builder reads it, then handed back with one
      // of them edited: the others keep their values.
      final stored = JsonValue.of(const [
        {
          'column': 'name',
          'op': 'in',
          'value': ['a,b', 'c'],
        },
        {'column': 'name', 'op': 'contains', 'value': ' '},
        {
          'column': 'n',
          'op': 'in',
          'value': [1, 2],
        },
        {'column': 'n', 'op': 'between', 'value': '1,2,3'},
        {'column': 'n', 'op': 'eq', 'value': '5'},
        {'column': 'name', 'op': 'in', 'value': 'x, y'},
      ]);
      final was = flatConditionsOf(stored);
      CondEdit same(Cond c) => CondEdit(
        from: c.index,
        column: c.column,
        op: c.op,
        value: switch (condTakesOf(c.op, op)) {
          CondTakes.list => CondItemsEdit(condListTexts(c.value).lock),
          CondTakes.pair => CondPairEdit(
            condPairTexts(c.value).low,
            condPairTexts(c.value).high,
          ),
          _ => CondTextEdit(condValueText(c.value)),
        },
      );
      final again = conditionsOfEdits(
        [for (final c in was) CondOneEdit(same(c))].lock,
        stored,
        op,
      );
      expect(again.value.raw, stored.raw, reason: 'nothing typed again');
      expect(again.moved, {for (final c in was) c.index: c.index});

      // An item added to a list of numbers: the numbers stay numbers.
      final added = conditionsOfEdits(
        [
          CondOneEdit(
            edit(
              'n',
              CondOp.oneOf,
              CondItemsEdit(['1', '2', 'c'].lock),
              from: 2,
            ),
          ),
        ].lock,
        stored,
        op,
      );
      expect(added.value.raw, [
        {
          'column': 'n',
          'op': 'in',
          'value': [1, 2, 'c'],
        },
      ]);
    });

    test('a list reads its items; a pair that is none is said', () {
      expect(
        condListTexts(JsonValue.of(const ['a,b', 'c'])),
        ['a,b', 'c'],
      );
      expect(condListTexts(const JsonText('x, y')), ['x', 'y']);
      Cond between(Object? v) => Cond(
        index: 0,
        column: 'n',
        op: CondOperator.of(CondOp.between),
        value: JsonValue.of(v),
      );
      expect(condProblemOf(between([1, 5]), op), isNull);
      expect(condProblemOf(between(null), op), isNull, reason: 'none yet');
      expect(condProblemOf(between('1,2,3'), op), CondProblem.pair);
      expect(condProblemOf(between([1, 2, 3]), op), CondProblem.pair);
      expect(condProblemOf(between([1, null]), op), CondProblem.pair);
      expect(condPairTexts(const JsonText('1,2,3')).low, '1,2,3');
    });

    test('an operator of a newer engine is kept and takes one value', () {
      const near = CondOperator('near');
      expect(near.known, isNull);
      expect(condTakesOf(near, op), CondTakes.value);
      final typed = conditionsOfEdits(
        [
          const CondOneEdit(
            CondEdit(column: 'n', op: near, value: CondTextEdit('5')),
          ),
        ].lock,
        null,
        op,
      );
      expect(typed.value.raw, [
        {'column': 'n', 'op': 'near', 'value': 5},
      ]);
    });

    test('conditions are numbered through their groups', () {
      final nodes = flowDef()['nodes']! as Map<String, Object?>;
      final edit = nodes['edit']! as Map<String, Object?>;
      final all = flatConditionsOf(JsonValue.of(edit['conditions']));
      expect(
        [for (final c in all) (c.index, c.column)],
        [
          (0, 'n'),
          (1, 'name'),
          (2, 'ok'),
        ],
      );
    });

    test('33 conditions or a list of 257 items is refused', () {
      JsonValue many(int n) => JsonValue.of([
        for (var i = 0; i < n; i++) {'column': 'n', 'op': 'gt', 'value': i},
      ]);
      expect(condRefusalOf(many(maxConditions)), isNull);
      expect(condRefusalOf(many(maxConditions + 1)), CondRefusal.tooMany);
      JsonValue list(int n) => JsonValue.of([
        {
          'column': 'n',
          'op': CondOp.oneOf.wire,
          'value': [for (var i = 0; i < n; i++) i].join(','),
        },
      ]);
      expect(condRefusalOf(list(maxInItems)), isNull);
      expect(condRefusalOf(list(maxInItems + 1)), CondRefusal.tooManyItems);
    });

    test('the operators suit the kind of the column', () {
      List<String> names(ColumnKind k) => [
        for (final o in operatorsFor(op, k)) o.wire,
      ];
      expect(names(ColumnKind.boolean), [
        'is_true',
        'is_false',
        'is_empty',
        'has_value',
      ]);
      expect(names(ColumnKind.number), contains('between'));
      expect(names(ColumnKind.number), isNot(contains('contains')));
      expect(names(ColumnKind.unknown), op.choices.unlock);
      // An operator the catalog puts in no group this Studio knows suits
      // every column.
      final newer = op.copyWith(choices: op.choices.add('near'));
      expect(
        [for (final o in operatorsFor(newer, ColumnKind.boolean)) o.wire],
        contains('near'),
      );
    });
  });

  test('a map of cells is typed as rows of a column and a value', () {
    final cells = cellsOfRows(
      JsonValue.of(const [
        {'column': ' state ', 'value': 'done'},
        {'column': 'n', 'value': '7'},
        {'column': '', 'value': 'lost'},
        {'column': 'note', 'value': ''},
      ]),
    );
    expect(cells.raw, {'state': 'done', 'n': 7, 'note': null});
    expect(cellRowsOf(cells), [
      {'column': 'state', 'value': 'done'},
      {'column': 'n', 'value': '7'},
      {'column': 'note', 'value': ''},
    ]);
  });

  group('the view', () {
    test('a trigger block has its mark, its ports their roles', () {
      final v = viewOf(stateOf());
      final edit = blockOf(v, 'edit');
      expect(edit.nature, BlockNature.trigger);
      expect(blockOf(v, 'f').nature, BlockNature.binding);
      final roles = {for (final r in edit.rows) r.name: r.role};
      expect(roles['trigger'], PortRole.trigger);
      expect(roles['ok'], PortRole.event);
    });

    test('a table editor names its variable; a fed one warns', () {
      final plain = blockOf(viewOf(stateOf()), 'edit');
      expect(plain.ref, 'rows');
      expect(plain.warn, isNull);
      final fed = blockOf(viewOf(stateOf(fedTable: true)), 'edit');
      expect(fed.warn, BlockWarn.liveTable);

      final i = viewOf(
        stateOf(fedTable: true, selected: 'edit'),
      ).inspector!;
      final table = i.rows.whereType<ParamRowView>().firstWhere(
        (r) => r.id == const FieldId.param('table'),
      );
      expect(table.editor, ParamRowEditor.choice);
      expect(table.choices, ['rows'], reason: 'the flow has one table');
      expect(table.warn, RowWarn.liveTable);
      final cells = i.rows.whereType<ParamRowView>().firstWhere(
        (r) => r.id == const FieldId.param('cells'),
      );
      expect(cells.editor, ParamRowEditor.rows);
      expect(cells.rows!.rows.single.unlock, {
        'column': 'state',
        'value': 'done',
      });
    });

    test('the conditions are one builder; its value ports are folded', () {
      final i = viewOf(stateOf(selected: 'f')).inspector!;
      final b = i.rows.whereType<ConditionsRowView>().single;
      final one = b.items.single as ConditionOneView;
      expect(one.condition.op.known, CondOp.lt);
      expect(one.condition.value, '10');
      expect(one.condition.port, 'value.0');
      expect(one.condition.bound, isTrue, reason: 'src feeds value.0');
      expect(b.match?.value, CondMatch.all);
      expect(b.mode?.value, FilterMode.keep);
      expect(b.mode?.choices, FilterMode.values);
      expect(b.matchChoices, CondMatch.values);
      final folded = {
        for (final r in i.rows)
          if (r.folded) r.id,
      };
      expect(
        folded,
        containsAll(const <FieldId>[
          FieldId.input('value.0'),
          FieldId.param('match'),
          FieldId.param('mode'),
          FieldId.param('expr'),
        ]),
      );
    });

    test('every unbound trigger port is a Run row', () {
      final i = viewOf(stateOf(selected: 'c')).inspector!;
      final run = i.rows.whereType<RunRowView>().single;
      expect(run.id, const FieldId.input('reset'));
      expect(run.role, PortRole.trigger);
      expect(run.off, isNull);
    });
  });

  group('on live data', () {
    ParamRowView param(InspectorView i, String name) => i.rows
        .whereType<ParamRowView>()
        .firstWhere((r) => r.id == FieldId.param(name));

    test('the table a hint names: a port of the block, or its variable', () {
      final s = stateOf(
        ports: {'in:f.in': people, 'out:rows.out': people},
      );
      final d = s.flowEditor.draft!;
      LiveValue? of(String key) => s.flowEditor.ports[key];
      LiveValue? Function(String) liveOf(FlowBlock _) => of;
      // `of: in`: what comes into the port.
      expect(
        hintTableOf(
          d.blocks['f']!,
          types['table_filter'],
          d,
          'in',
          of,
          liveOf,
        )?.columns,
        ['n', 'name', 'ok'],
      );
      // `of: table`: what the variable the parameter names holds.
      expect(
        hintTableOf(
          d.blocks['edit']!,
          types['table_edit_rows'],
          d,
          'table',
          of,
          liveOf,
        )?.columns,
        ['n', 'name', 'ok'],
      );
      // No value yet, a value that is no table, a variable that is not
      // there: none.
      expect(
        hintTableOf(
          d.blocks['sel']!,
          types['table_select_columns'],
          d,
          'in',
          of,
          liveOf,
        ),
        isNull,
      );
      expect(
        hintTableOf(
          d.blocks['orphan']!,
          types['table_remove_rows'],
          d,
          'table',
          of,
          liveOf,
        ),
        isNull,
      );
    });

    test(
      'the operators are narrowed to the kind of the column; a stored '
      'operator the kind does not suit is offered all the same, and said',
      () {
        // `n` holds numbers; the second condition compares it as a text.
        final s = stateOf(
          selected: 'f',
          ports: {'in:f.in': people},
          filter: const [
            {'column': 'n', 'op': 'lt', 'value': 10},
            {'column': 'n', 'op': 'starts_with', 'value': '1'},
            {'column': 'ok', 'op': 'near', 'value': 1},
          ],
        );
        final b = viewOf(s).inspector!.rows
            .whereType<ConditionsRowView>()
            .single;
        expect(b.columns, ['n', 'name', 'ok']);
        final conds = [
          for (final i in b.items) (i as ConditionOneView).condition,
        ];
        List<String> names(ConditionView c) => [
          for (final o in c.operators) o.op.wire,
        ];
        expect(names(conds[0]), contains('between'));
        expect(names(conds[0]), isNot(contains('contains')));
        expect(conds[0].operators.every((o) => o.suits), isTrue);
        // Its own operator: there, last, and marked.
        expect(names(conds[1]).last, 'starts_with');
        expect(conds[1].operators.last.suits, isFalse);
        expect(conds[1].operators.where((o) => !o.suits).length, 1);
        // An operator this Studio does not know: there under its name.
        expect(names(conds[2]).last, 'near');
        expect(conds[2].operators.last.op.known, isNull);
        expect(conds[2].operators.last.takes, CondTakes.value);
      },
    );

    test('a column is picked from the live table: one, several, a cell', () {
      final i = viewOf(
        stateOf(selected: 'sel', ports: {'in:sel.in': people}),
      ).inspector!;
      final columns = param(i, 'columns');
      expect(columns.editor, ParamRowEditor.columns);
      expect(columns.choices, ['n', 'name', 'ok']);

      final e = viewOf(
        stateOf(selected: 'edit', ports: {'out:rows.out': people}),
      ).inspector!;
      final cells = param(e, 'cells').rows!;
      expect(cells.columns.first.choices, ['n', 'name', 'ok']);
      expect(cells.columns.first.suggest, isTrue);
    });

    test('a repeat binds an input to a column of its live table', () {
      final def = {
        'id': 'tbl',
        'version': 1,
        'blocks': {
          'per_row': {
            'inputs': [
              {'name': 'host', 'to': 'h.in'},
            ],
            'outputs': <Object?>[],
            'nodes': {
              'h': {'type': 'hub'},
            },
            'edges': <Object?>[],
          },
        },
        'nodes': {
          'rep': {
            'type': 'repeat',
            'block': 'per_row',
            'columns': {'host': 'name'},
          },
        },
        'edges': <Object?>[],
      };
      final draft = flowDraftOf('tbl', Value.from(def));
      final s = stateOf(
        selected: 'rep',
        ports: {'in:rep.in': people},
      ).copyWith.flowEditor(draft: draft, deployed: draft);
      final binding = param(viewOf(s).inspector!, 'columns').rows!;
      expect([for (final c in binding.columns) c.key], ['input', 'column']);
      expect(binding.columns.first.choices, ['host']);
      expect(binding.columns.last.choices, ['n', 'name', 'ok']);
      expect(binding.columns.last.suggest, isTrue);
    });

    test('the usual values of a text are its menu (`suggestions`)', () {
      final i = viewOf(stateOf(selected: 'roll')).inspector!;
      final interval = param(i, 'interval');
      expect(interval.editor, ParamRowEditor.suggest);
      expect(interval.choices, contains('15m'));
    });

    test('a join picks each column from its own table; rename is rows', () {
      final left = live({
        'columns': ['id', 'l'],
        'rows': <Object?>[],
      });
      final i = viewOf(
        stateOf(
          selected: 'join',
          ports: {'in:join.left': left, 'in:join.right': people},
        ),
      ).inspector!;
      expect(param(i, 'left_column').choices, ['id', 'l']);
      expect(param(i, 'right_column').choices, ['n', 'name', 'ok']);
      final rename = param(i, 'rename');
      expect(rename.editor, ParamRowEditor.rows);
      expect([for (final c in rename.rows!.columns) c.key], ['from', 'to']);
      expect(rename.rows!.columns.first.choices, ['n', 'name', 'ok']);
      expect(rename.rows!.columns.last.choices, isEmpty);
      // What the catalog says of each key: it must be there, and what it is.
      expect(rename.rows!.columns.every((c) => c.required), isTrue);
      expect(rename.rows!.columns.first.about, 'A column of right.');
      final roll = param(
        viewOf(stateOf(selected: 'roll')).inspector!,
        'aggregates',
      );
      expect(
        [for (final c in roll.rows!.columns) c.required],
        [true, true, false],
        reason: '`as` may be left out',
      );
      expect(rename.rows!.rows.single.unlock, {'from': 'n', 'to': 'right_n'});
    });

    test('table_append takes tables on inputs it adds and removes', () {
      final app = blockOf(viewOf(stateOf()), 'app');
      expect(app.variadic, isNotNull);
      expect(
        [
          for (final r in app.rows)
            if (r.inPort != null) r.inPort,
        ],
        ['in.0', 'in.1'],
      );
    });

    test('an editor of no table variable warns', () {
      RowWarn? warn(String id) =>
          param(viewOf(stateOf(selected: id)).inspector!, 'table').warn;
      expect(warn('orphan'), RowWarn.noTable, reason: 'no block of that id');
      expect(warn('bad'), RowWarn.noTable, reason: 'a counter is no table');
      expect(warn('edit'), isNull);
    });

    test('an error output that says why frames the block', () {
      final said = viewOf(
        stateOf(ports: {'out:join.error': live('no column id in right')}),
      );
      expect(blockOf(said, 'join').error, 'no column id in right');
      expect(blockOf(viewOf(stateOf()), 'join').error, isNull);
      // An `error` that is an event (a table editor's) frames nothing.
      final event = viewOf(
        stateOf(ports: {'out:edit.error': live('refused')}),
      );
      expect(blockOf(event, 'edit').error, isNull);
    });

    test('sample_and_hold: its trigger is a Run row, its block a trigger '
        'block', () {
      final v = viewOf(stateOf(selected: 'sh'));
      expect(blockOf(v, 'sh').nature, BlockNature.trigger);
      final run = v.inspector!.rows.whereType<RunRowView>().single;
      expect(run.id, const FieldId.input('trigger'));
    });

    test('a broker without roles: only the trigger of a block run by hand', () {
      // The catalog of a broker from before spec 06 0.2.46: no `roles`,
      // no `kind`.
      final older = [
        for (final t in catalog0246())
          {...t}
            ..remove('roles')
            ..remove('kind'),
      ];
      final c = viewOf(stateOf(selected: 'c', types: older));
      expect(c.inspector!.rows.whereType<RunRowView>(), isEmpty);
      expect(blockOf(c, 'c').nature, isNull);
      expect(blockOf(c, 'c').rows.every((r) => r.role == null), isTrue);
      final e = viewOf(stateOf(selected: 'edit', types: older));
      expect(
        e.inspector!.rows.whereType<RunRowView>().single.id,
        const FieldId.input('trigger'),
      );
    });
  });

  group('a table editor inside a custom block', () {
    // The engine resolves `table` to the nearest node of that id, from
    // the editor's own level outwards (`edits::check`, ADR 0077 §1): it
    // must be a table variable.
    Map<String, Object?> nested({bool fed = false}) => {
      'id': 'tbl',
      'version': 1,
      'blocks': {
        'inner': {
          'inputs': <Object?>[],
          'outputs': <Object?>[],
          'nodes': {
            'local': {'type': 'table'},
            'shadow': {'type': 'counter'},
            'own': {'type': 'table_remove_rows', 'table': 'local'},
            'out': {'type': 'table_remove_rows', 'table': 'rows'},
            'hidden': {'type': 'table_remove_rows', 'table': 'shadow'},
            'none': {'type': 'table_remove_rows', 'table': 'nope'},
          },
          'edges': <Object?>[],
        },
      },
      'nodes': {
        'src': {'type': 'const', 'value': 1},
        'rows': {'type': 'table'},
        // A table the block hides behind a node of its own.
        'shadow': {'type': 'table'},
        'a1': {'type': 'block:inner'},
      },
      'edges': [
        if (fed) ['src.out', 'rows.in'],
      ],
    };

    Store<AppState> entered({bool fed = false, bool instance = true}) {
      final draft = flowDraftOf('tbl', Value.from(nested(fed: fed)));
      return fakeStore(
        initial: stateOf().copyWith.flowEditor(
          draft: draft,
          deployed: draft,
        ),
      )..dispatchSync(
        EnterBlockAction('inner', instance: instance ? 'a1' : null),
      );
    }

    ParamRowView table(Store<AppState> s, String id) {
      s.dispatchSync(SelectBlocksAction([id]));
      return viewOf(s.state).inspector!.rows
          .whereType<ParamRowView>()
          .firstWhere(
            (r) => r.id == const FieldId.param('table'),
          );
    }

    test('it may name a table variable of an outer level', () {
      final s = entered();
      expect(table(s, 'out').warn, isNull, reason: 'rows is one level up');
      expect(table(s, 'own').warn, isNull);
      expect(
        table(s, 'out').choices,
        ['local', 'rows'],
        reason: 'its own, then the outer ones no node of its own hides',
      );
      expect(table(s, 'none').warn, RowWarn.noTable);
      expect(table(s, 'none').choices, [
        'local',
        'rows',
        'nope',
      ], reason: 'the name it holds is read beside its warning');
      expect(
        table(s, 'hidden').warn,
        RowWarn.noTable,
        reason: 'the nearest node of that id is a counter',
      );
    });

    test('an outer variable fed by a wire warns the same', () {
      final s = entered(fed: true);
      expect(table(s, 'out').warn, RowWarn.liveTable);
      s.dispatchSync(SelectBlocksAction(const []));
      expect(blockOf(viewOf(s.state), 'out').warn, BlockWarn.liveTable);
      expect(
        blockOf(viewOf(s.state), 'out').ref,
        isNull,
        reason: 'no line: the variable is not on this canvas',
      );
      expect(blockOf(viewOf(s.state), 'own').ref, 'local');
    });

    test('opened from the palette, the outer levels are not known', () {
      final s = entered(instance: false);
      expect(table(s, 'out').warn, isNull, reason: 'it may be outside');
      expect(table(s, 'none').warn, isNull);
      expect(table(s, 'hidden').warn, RowWarn.noTable, reason: 'known here');
      expect(table(s, 'out').choices, [
        'local',
        'rows',
      ], reason: 'its own, and the one it names');
    });
  });

  group('in the store', () {
    late FakeWyrmApi api;
    late Store<AppState> s;

    setUp(() async {
      final login = FakeLogin();
      api = login.session.api;
      s = fakeStore(login: login);
      await s.dispatchAndWait(SetGatewayAction('http://g'));
      await s.dispatchAndWait(SetUserAction('admin'));
      await s.dispatchAndWait(SetPasswordAction('pw'));
      await s.dispatchAndWait(LogInAction());
      api
        ..invokes['wy/central/dataflows ▸ node_types'] = [
          Value.from(catalog0246()),
        ]
        ..invokes['wy/central/dataflows/tbl ▸ history'] = [
          Value.from([flowDef()]),
        ]
        ..invokes['wy/central/dataflows ▸ validate'] = [
          Value.from({'ok': true}),
        ];
      await s.dispatchAndWait(LoadFlowAction('tbl'));
    });

    Future<Map<String, Object?>> run(String block, String port) async {
      api.invokes['wy/central/dataflows/tbl ▸ trigger'] = [const VNull()];
      await s.dispatchAndWait(SelectBlocksAction([block]));
      await s.dispatchAndWait(RunBlockAction(FieldId.input(port)));
      await s.waitAllActions([]);
      final call = api.calls.lastWhere((c) => c.action == 'trigger');
      expect(call.key, 'wy/central/dataflows/tbl');
      return (toDart(call.args)! as Map).cast<String, Object?>();
    }

    test(
      'Run of the trigger of a block run by hand is one run of it',
      () async {
        expect(await run('edit', 'trigger'), {'node': 'edit'});
      },
    );

    test('Run of another trigger port puts an event on it', () async {
      expect(await run('c', 'reset'), {'node': 'c', 'port': 'reset'});
    });

    test('a run block starts by its port `start`', () async {
      expect(await run('r', 'start'), {'node': 'r', 'port': 'start'});
    });

    test('sample_and_hold takes a sample by its port `trigger`', () async {
      expect(await run('sh', 'trigger'), {'node': 'sh', 'port': 'trigger'});
    });

    test('several columns are stored as the list the engine reads', () async {
      const columns = FieldId.param('columns');
      Object? stored(String block, String param) =>
          s.state.flowEditor.draft!.blocks[block]!.cfg[param];
      // Picked in the inspector: the names as they are.
      await s.dispatchAndWait(
        PickColumnsAction('sel', columns, ['a', 'b c', 'd,e'].lock),
      );
      expect(stored('sel', 'columns'), ['a', 'b c', 'd,e']);
      await s.dispatchAndWait(SelectBlocksAction(['sel']));
      final row = viewOf(s.state).inspector!.rows
          .whereType<ParamRowView>()
          .firstWhere((r) => r.id == columns);
      expect(row.editor, ParamRowEditor.columns);
      expect(row.selected, ['a', 'b c', 'd,e'], reason: 'read back the same');
      // Typed whole (the value viewer): a JSON list is that list, a text
      // is names with commas between, as the engine splits it.
      await s.dispatchAndWait(
        TypeFieldAction('sel', columns, '["a","b c"]', whole: true),
      );
      expect(stored('sel', 'columns'), ['a', 'b c']);
      await s.dispatchAndWait(
        TypeFieldAction('sel', columns, ' x, y ', whole: true),
      );
      expect(stored('sel', 'columns'), ['x', 'y']);
      // Every parameter of several columns, by the catalog's hint.
      const ignore = FieldId.param('ignore_columns');
      await s.dispatchAndWait(PickColumnsAction('tr', ignore, ['n'].lock));
      expect(stored('tr', 'ignore_columns'), ['n']);
      await s.dispatchAndWait(
        PickColumnsAction('tr', ignore, const IListConst([])),
      );
      expect(stored('tr', 'ignore_columns'), isNull, reason: 'none: default');
      // A parameter that holds no columns takes none.
      await s.dispatchAndWait(
        PickColumnsAction('f', const FieldId.param('mode'), ['a'].lock),
      );
      expect(stored('f', 'mode'), isNull);
    });

    test('too many conditions are not written', () async {
      await s.dispatchAndWait(SelectBlocksAction(['f']));
      IList<CondItemEdit> conds(int n) => [
        for (var i = 0; i < n; i++)
          CondOneEdit(
            CondEdit(
              column: 'n',
              op: CondOperator.of(CondOp.gt),
              value: CondTextEdit('$i'),
            ),
          ),
      ].lock;
      const field = FieldId.param('conditions');
      await s.dispatchAndWait(SetConditionsAction('f', field, conds(2)));
      expect(
        s.state.flowEditor.draft!.blocks['f']!.cfg['conditions'],
        [
          {'column': 'n', 'op': 'gt', 'value': 0},
          {'column': 'n', 'op': 'gt', 'value': 1},
        ],
      );
      await s.dispatchAndWait(
        SetConditionsAction('f', field, conds(maxConditions + 1)),
      );
      expect(
        (s.state.flowEditor.draft!.blocks['f']!.cfg['conditions']! as List)
            .length,
        2,
      );
    });
  });
}
