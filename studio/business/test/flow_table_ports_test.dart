import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/load_flow_action.dart';
import 'package:business/redux/flow_editor/actions/set_conditions_action.dart';
import 'package:business/redux/flow_editor/actions/set_field_pin_action.dart';
import 'package:business/redux/flow_editor/actions/type_field_action.dart';
import 'package:business/redux/flow_editor/actions/undo_flow_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/wyrm/mappers/table_blocks.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/cond_match.dart';
import 'package:models/cond_op.dart';
import 'package:models/field_id.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/catalog_0246.dart';
import 'support/fake_wyrm.dart';

// The ports a list of conditions and a map of cells make (`value.<n>`,
// `cell.<column>`, ADR 0077) follow what they belong to: a wire and a pin
// move with their condition or their column, and leave with it, in the one
// state that changes the parameter.

Map<String, Object?> def() => {
  'id': 'tbl',
  'version': 1,
  'nodes': {
    'src': {'type': 'const', 'value': 1},
    'other': {'type': 'const', 'value': 2},
    'rows': {'type': 'table'},
    'f': {
      'type': 'table_filter',
      'conditions': [
        {'column': 'a', 'op': 'gt', 'value': 1},
        {'column': 'b', 'op': 'gt', 'value': 2},
        {'column': 'c', 'op': 'gt', 'value': 3},
      ],
    },
    'g': {
      'type': 'table_remove_rows',
      'table': 'rows',
      'conditions': [
        {'column': 'a', 'op': 'gt', 'value': 1},
        {
          'match': 'any',
          'conditions': [
            {'column': 'b', 'op': 'gt', 'value': 2},
            {'column': 'c', 'op': 'gt', 'value': 3},
          ],
        },
        {'column': 'd', 'op': 'gt', 'value': 4},
      ],
    },
    'edit': {
      'type': 'table_edit_rows',
      'table': 'rows',
      'cells': {'state': 'done', 'n': 1},
    },
    'sink': {'type': 'counter'},
  },
  'edges': [
    ['rows.out', 'f.in'],
    ['src.out', 'f.value.1'],
    ['src.out', 'g.value.2'],
    ['other.out', 'g.value.3'],
    ['src.out', 'edit.cell.state'],
  ],
};

CondEdit cond(String column, {int? from, String value = ''}) => CondEdit(
  from: from,
  column: column,
  op: CondOperator.of(CondOp.gt),
  value: CondTextEdit(value),
);

void main() {
  late Store<AppState> s;

  setUp(() async {
    final login = FakeLogin();
    s = fakeStore(login: login);
    await s.dispatchAndWait(SetGatewayAction('http://g'));
    await s.dispatchAndWait(SetUserAction('admin'));
    await s.dispatchAndWait(SetPasswordAction('pw'));
    await s.dispatchAndWait(LogInAction());
    login.session.api
      ..invokes['wy/central/dataflows ▸ node_types'] = [
        Value.from(catalog0246()),
      ]
      ..invokes['wy/central/dataflows/tbl ▸ history'] = [
        Value.from([def()]),
      ]
      ..invokes['wy/central/dataflows ▸ validate'] = [
        Value.from({'ok': true}),
      ];
    await s.dispatchAndWait(LoadFlowAction('tbl'));
  });

  /// The wires into [block], as `<from> → <port>`.
  List<String> into(String block) => [
    for (final e in s.state.flowEditor.draft!.edges)
      if (e.to == block) '${e.from} → ${e.toPort}',
  ];
  Map<String, bool> pins(String block) =>
      s.state.flowEditor.draft!.blocks[block]!.pins.unlock;
  Object? cfg(String block, String param) =>
      s.state.flowEditor.draft!.blocks[block]!.cfg[param];
  const conditions = FieldId.param('conditions');

  group('the wire into value.<n> follows its condition', () {
    test('removing the condition before it moves it down', () async {
      await s.dispatchAndWait(
        SetFieldPinAction('f', const FieldId.input('value.2'), pinned: true),
      );
      expect(pins('f'), {'in:value.2': true});
      final before = s.state.flowEditor.draft;
      await s.dispatchAndWait(
        SetConditionsAction(
          'f',
          conditions,
          [
            CondOneEdit(cond('b', from: 1, value: '2')),
            CondOneEdit(cond('c', from: 2, value: '3')),
          ].lock,
        ),
      );
      expect(cfg('f', 'conditions'), [
        {'column': 'b', 'op': 'gt', 'value': 2},
        {'column': 'c', 'op': 'gt', 'value': 3},
      ]);
      expect(into('f'), ['rows → in', 'src → value.0'], reason: 'b is 0 now');
      expect(pins('f'), {'in:value.1': true}, reason: 'the pin of c');
      // One step: Undo brings the list, the wire and the pin back together.
      await s.dispatchAndWait(UndoFlowAction());
      expect(s.state.flowEditor.draft, before);
    });

    test('removing its condition drops it', () async {
      await s.dispatchAndWait(
        SetConditionsAction(
          'f',
          conditions,
          [
            CondOneEdit(cond('a', from: 0, value: '1')),
            CondOneEdit(cond('c', from: 2, value: '3')),
          ].lock,
        ),
      );
      expect(into('f'), ['rows → in'], reason: 'not left on value.1, now c');
    });

    test(
      'one condition left: no wire names a port that is not there',
      () async {
        await s.dispatchAndWait(
          SetConditionsAction(
            'f',
            conditions,
            [CondOneEdit(cond('c', from: 2, value: '3'))].lock,
          ),
        );
        expect(into('f'), ['rows → in']);
      },
    );

    test('a new order moves every wire', () async {
      await s.dispatchAndWait(
        SetConditionsAction(
          'f',
          conditions,
          [
            CondOneEdit(cond('c', from: 2, value: '3')),
            CondOneEdit(cond('new')),
            CondOneEdit(cond('b', from: 1, value: '2')),
            CondOneEdit(cond('a', from: 0, value: '1')),
          ].lock,
        ),
      );
      expect(into('f'), ['rows → in', 'src → value.2']);
    });

    test('the numbers run through the groups, as the engine counts', () async {
      // a | any(b, c) | d  →  any(c) | d: c was 2 and is 0, d was 3 and is 1.
      await s.dispatchAndWait(
        SetConditionsAction(
          'g',
          conditions,
          [
            CondGroupEdit(
              CondMatch.any,
              [cond('c', from: 2, value: '3')].lock,
            ),
            CondOneEdit(cond('d', from: 3, value: '4')),
          ].lock,
        ),
      );
      expect(into('g'), ['src → value.0', 'other → value.1']);
      expect(cfg('g', 'conditions'), [
        {
          'match': 'any',
          'conditions': [
            {'column': 'c', 'op': 'gt', 'value': 3},
          ],
        },
        {'column': 'd', 'op': 'gt', 'value': 4},
      ]);
    });

    test(
      'a list typed whole keeps the wires of the ports it still has',
      () async {
        await s.dispatchAndWait(
          TypeFieldAction(
            'f',
            conditions,
            '[{"column":"x","op":"equals","value":"5"}]',
            whole: true,
          ),
        );
        expect(cfg('f', 'conditions'), [
          {'column': 'x', 'op': 'equals', 'value': '5'},
        ]);
        expect(into('f'), ['rows → in'], reason: 'value.1 is gone');
      },
    );
  });

  group('the wire into cell.<column> follows its column', () {
    const cells = FieldId.param('cells');

    test('a column renamed takes its wire and its pin along', () async {
      await s.dispatchAndWait(
        SetFieldPinAction('edit', const FieldId.input('cell.n'), pinned: true),
      );
      expect(pins('edit'), {'in:cell.n': true});
      await s.dispatchAndWait(
        TypeFieldAction(
          'edit',
          cells,
          '[{"column":"status","value":"done"},{"column":"n","value":"1"}]',
        ),
      );
      expect(cfg('edit', 'cells'), {'status': 'done', 'n': 1});
      expect(into('edit'), ['src → cell.status']);
      await s.dispatchAndWait(
        TypeFieldAction(
          'edit',
          cells,
          '[{"column":"status","value":"done"},{"column":"count","value":"1"}]',
        ),
      );
      expect(pins('edit'), {'in:cell.count': true});
      expect(into('edit'), ['src → cell.status']);
    });

    test('a column removed drops its wire', () async {
      await s.dispatchAndWait(
        TypeFieldAction('edit', cells, '[{"column":"n","value":"1"}]'),
      );
      expect(cfg('edit', 'cells'), {'n': 1});
      expect(into('edit'), isEmpty);
    });

    test('a value typed moves no wire', () async {
      await s.dispatchAndWait(
        TypeFieldAction(
          'edit',
          cells,
          '[{"column":"state","value":"open"},{"column":"n","value":"1"}]',
        ),
      );
      expect(into('edit'), ['src → cell.state']);
    });
  });
}
