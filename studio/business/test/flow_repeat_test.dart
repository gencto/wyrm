import 'package:business/wyrm/decode/block_library.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:business/wyrm/decode/flow_def.dart';
import 'package:business/wyrm/mappers/block_cfg.dart';
import 'package:business/wyrm/mappers/flow_blocks.dart';
import 'package:business/wyrm/mappers/flow_fields.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/flow_draft.dart';
import 'package:wyrm_client/wyrm_client.dart';

/// A `repeat` over the rows of a table (spec 06 0.2.44): its `columns`
/// and `values` bind only the inputs of its block that are not read-only.
void main() {
  FlowDraft read(Map<String, Object?> def) =>
      switch (flowReadOf(def['id']! as String, Value.from(def))) {
        Valid(:final value) => value.draft,
        Invalid(:final field, :final reason) => fail('$field: $reason'),
      };

  final flow = read({
    'id': 'rollout',
    'blocks': {
      'per_broker': {
        'inputs': [
          {'name': 'host', 'to': 'c.in'},
          {'name': 'profile', 'to': 'c.in'},
          {'name': 'row', 'to': 'c.in', 'read_only': true},
        ],
        'outputs': <Object?>[],
        'nodes': {
          'c': {'type': 'hub'},
          'm': {'type': 'map'},
        },
        'edges': [
          ['m.row', 'c.in'],
        ],
      },
    },
    'nodes': {
      'r': {
        'type': 'repeat',
        'block': 'per_broker',
        'columns': {'host': 'ip', 'row': 'id'},
        'values': {'profile': 'edge'},
      },
      'other': {'type': 'repeat', 'block': 'missing'},
    },
  });

  test('the inputs a repeat binds: every input of its block but a '
      'read-only one', () {
    expect(repeatBindableOf(flow, flow.blocks['r']!), ['host', 'profile']);
    expect(repeatBindableOf(flow, flow.blocks['other']!), isNull);
    final cols = repeatBindingColumns(BlockCfgKey.columns, ['host']);
    expect(cols, const [
      ListColumn('input', choices: ['host']),
      ListColumn('column'),
    ]);
    expect(
      repeatBindingColumns(BlockCfgKey.operandValues, const []).last.key,
      'value',
    );
    // The columns of the live table, when one is known: a menu of the
    // usual values of the column (catalog `values: {editor: column}`); a
    // constant has none.
    expect(
      repeatBindingColumns(
        BlockCfgKey.columns,
        ['host'],
        columns: ['ip', 'id'],
      ).last,
      const ListColumn('column', choices: ['ip', 'id'], suggest: true),
    );
    expect(
      repeatBindingColumns(
        BlockCfgKey.operandValues,
        ['host'],
        columns: ['ip', 'id'],
      ).last,
      const ListColumn('value'),
    );
  });

  test('columns and values are rows of an input and what binds it, and '
      'back a map', () {
    final r = flow.blocks['r']!;
    final columns = JsonValue.of(r.cfg['columns']);
    expect(repeatBindingRows(columns, BlockCfgKey.columns), [
      {'input': 'host', 'column': 'ip'},
      {'input': 'row', 'column': 'id'},
    ]);
    final rows = JsonValue.of(const [
      {'input': 'host', 'column': ' ip '},
      {'input': '', 'column': 'dropped'},
      {'input': 'profile', 'column': 'kind'},
    ]);
    expect(repeatBindingOf(rows, BlockCfgKey.columns).raw, {
      'host': 'ip',
      'profile': 'kind',
    });
    final values = JsonValue.of(const [
      {'input': 'profile', 'value': 'edge'},
      {'input': 'retries', 'value': '3'},
      {'input': 'on', 'value': 'true'},
      {'input': 'none', 'value': ''},
    ]);
    expect(repeatBindingOf(values, BlockCfgKey.operandValues).raw, {
      'profile': 'edge',
      'retries': 3,
      'on': true,
      'none': null,
    });
    expect(
      repeatBindingOf(const JsonText('{}'), BlockCfgKey.columns),
      const JsonText('{}'),
      reason: 'a text that is no rows stays as typed',
    );
    expect(isRepeatBinding(r.type, BlockCfgKey.columns), isTrue);
    expect(isRepeatBinding(r.type, BlockCfgKey.block), isFalse);
  });

  test('list_blocks names the read-only inputs of a library block', () {
    final b = blockInfoOf(
      Value.from({
        'name': 'per_broker',
        'version': 2,
        'inputs': ['host', 'row'],
        'outputs': <String>[],
        'read_only': ['row'],
      }),
    ).orNull!;
    expect(b.readOnly.unlock, ['row']);
    final older = blockInfoOf(
      Value.from({
        'name': 'x',
        'inputs': ['a'],
      }),
    ).orNull!;
    expect(older.readOnly, isEmpty);
  });
  test('a repeat uses its block: counted, kept from delete, renamed with '
      'it, copied with it', () {
    expect(instancesOf(flow, 'per_broker'), 1);
    expect(removeBlock(flow, 'per_broker'), isNull, reason: 'r runs it');
    expect(instancesOf(flow, 'missing'), 1);
    final renamed = renameBlock(flow, 'per_broker', 'node_setup')!;
    expect(renamed.blocks['r']!.cfgText(BlockCfgKey.block), 'node_setup');
    expect(renamed.blocks['other']!.cfgText(BlockCfgKey.block), 'missing');
    expect(blockDefsOf(renamed).keys, contains('node_setup'));
    expect(
      blocksUsedBy(flow, blockDefsOf(flow)),
      ['per_broker'],
      reason: 'a copied repeat carries its block',
    );
  });

  test("Back from inside the block drops the repeat's bindings of an "
      'input it no longer has, or one that is read-only', () {
    final inner = resizeBoundary(
      insideDraftOf(flow, 'per_broker')!,
      input: true,
      add: false,
    )!;
    final r = foldInside(flow, 'per_broker', inner).blocks['r']!;
    expect(r.cfg['columns'], {'host': 'ip'}, reason: 'row gone');
    expect(r.cfg['values'], {'profile': 'edge'});
    expect(
      repeatCfgKeeping(r.cfg, {'host'}).containsKey('values'),
      isFalse,
      reason: 'no binding left: the key goes',
    );
    expect(
      identical(repeatCfgKeeping(r.cfg, {'host', 'profile'}), r.cfg),
      isTrue,
    );
  });
}
