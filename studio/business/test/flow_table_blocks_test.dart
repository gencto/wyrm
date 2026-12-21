import 'dart:convert';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/load_flow_action.dart';
import 'package:business/redux/flow_editor/actions/pick_columns_action.dart';
import 'package:business/redux/flow_editor/actions/run_block_action.dart';
import 'package:business/redux/flow_editor/actions/select_blocks_action.dart';
import 'package:business/redux/flow_editor/actions/type_field_action.dart';
import 'package:business/redux/flow_editor/models/flow_editor_state.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/site/models/site_state.dart';
import 'package:business/wyrm/decode/node_type.dart';
import 'package:business/wyrm/flow_view/block_view.dart';
import 'package:business/wyrm/flow_view/flow_view.dart';
import 'package:business/wyrm/flow_view/inspector_view.dart';
import 'package:business/wyrm/mappers/table_blocks.dart';
import 'package:business/wyrm/mappers/values.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/block_nature.dart';
import 'package:models/field_id.dart';
import 'package:models/grant.dart';
import 'package:models/hint_editor.dart';
import 'package:models/json_value.dart';
import 'package:models/node_type.dart';
import 'package:models/port_role.dart';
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
Map<String, Object?> flowDef({bool fedTable = false}) => {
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
      'conditions': [
        {'column': 'n', 'op': 'lt', 'value': 10},
      ],
    },
    'c': {'type': 'counter'},
    'sel': {'type': 'table_select_columns'},
    'tr': {'type': 'table_transpose'},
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

AppState stateOf({bool fedTable = false, String? selected}) =>
    AppState.initial().copyWith(
      site: SiteState(
        name: 'plant',
        max: Perm.config,
        grants: [const Grant(key: 'wy/plant/**', level: Perm.config)].lock,
      ),
      flowEditor: FlowEditorState(
        flowId: 'tbl',
        draft: flowDraftOf('tbl', Value.from(flowDef(fedTable: fedTable))),
        deployed: flowDraftOf('tbl', Value.from(flowDef(fedTable: fedTable))),
        types: catalog,
        version: 1,
        selectedBlock: selected,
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
      expect(op.groups['bool'], ['is_true', 'is_false']);
      expect(op.noValue, contains('is_empty'));
      final column = conds.items.firstWhere((i) => i.key == condColumnKey);
      expect((column.hint?.editor, column.hint?.of), (HintEditor.column, 'in'));
    });
  });

  group('conditions', () {
    final ops = types['table_filter']!.params
        .firstWhere((p) => p.name == 'conditions')
        .items;

    test('a value is typed by its operator; none for an operator without', () {
      JsonValue rows(List<Object?> v) => JsonValue.of(v);
      final typed = conditionsOfRows(
        rows([
          {'column': 'n', 'op': 'gt', 'value': '3'},
          {'column': 'name', 'op': 'equals', 'value': '5'},
          {'column': 'ok', 'op': 'is_true', 'value': 'x'},
          {'column': 'n', 'op': 'between', 'value': '1, 5'},
          {
            'match': '',
            'conditions': [
              {'column': ' a ', 'op': 'in', 'value': 'x,y'},
            ],
          },
        ]),
        ops,
      );
      expect(typed.raw, [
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
            {'column': 'a', 'op': 'in', 'value': 'x,y'},
          ],
        },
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
          'op': listOperator,
          'value': [for (var i = 0; i < n; i++) i].join(','),
        },
      ]);
      expect(condRefusalOf(list(maxInItems)), isNull);
      expect(condRefusalOf(list(maxInItems + 1)), CondRefusal.tooManyItems);
    });

    test('the operators suit the kind of the column', () {
      final op = ops.firstWhere((i) => i.key == condOpKey);
      expect(operatorsFor(op, ColumnKind.boolean), [
        'is_true',
        'is_false',
        'is_empty',
        'has_value',
      ]);
      expect(operatorsFor(op, ColumnKind.number), contains('between'));
      expect(operatorsFor(op, ColumnKind.number), isNot(contains('contains')));
      expect(operatorsFor(op, ColumnKind.unknown), op.choices.unlock);
      expect(operatorLabel('le'), '≤');
      expect(operatorLabel('starts_with'), 'starts with');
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
      expect(one.condition.op, 'lt');
      expect(one.condition.value, '10');
      expect(one.condition.port, 'value.0');
      expect(one.condition.bound, isTrue, reason: 'src feeds value.0');
      expect(b.match?.value, 'all');
      expect(b.mode?.value, 'keep');
      expect(b.matchChoices, ['all', 'any']);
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
      String conds(int n) => jsonEncode([
        for (var i = 0; i < n; i++) {'column': 'n', 'op': 'gt', 'value': '$i'},
      ]);
      const field = FieldId.param('conditions');
      await s.dispatchAndWait(TypeFieldAction('f', field, conds(2)));
      expect(
        s.state.flowEditor.draft!.blocks['f']!.cfg['conditions'],
        [
          {'column': 'n', 'op': 'gt', 'value': 0},
          {'column': 'n', 'op': 'gt', 'value': 1},
        ],
      );
      await s.dispatchAndWait(
        TypeFieldAction('f', field, conds(maxConditions + 1)),
      );
      expect(
        (s.state.flowEditor.draft!.blocks['f']!.cfg['conditions']! as List)
            .length,
        2,
      );
    });
  });
}
