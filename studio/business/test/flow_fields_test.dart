import 'dart:async';

import 'package:async_redux/async_redux.dart';
import 'package:business/redux/app_state.dart';
import 'package:business/redux/flow_editor/actions/connect_ports_action.dart';
import 'package:business/redux/flow_editor/actions/disconnect_edge_action.dart';
import 'package:business/redux/flow_editor/actions/load_flow_action.dart';
import 'package:business/redux/flow_editor/actions/rebind_edge_action.dart';
import 'package:business/redux/flow_editor/actions/resize_inputs_action.dart';
import 'package:business/redux/flow_editor/actions/set_block_form_action.dart';
import 'package:business/redux/flow_editor/actions/set_block_param_action.dart';
import 'package:business/redux/flow_editor/actions/watch_flow_action.dart';
import 'package:business/redux/login/actions/log_in_action.dart';
import 'package:business/redux/login/actions/set_gateway_action.dart';
import 'package:business/redux/login/actions/set_password_action.dart';
import 'package:business/redux/login/actions/set_user_action.dart';
import 'package:business/redux/services/flow_watch/flow_watch.dart';
import 'package:business/wyrm/decode/flow_def.dart';
import 'package:business/wyrm/decode/node_type.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:business/wyrm/mappers/flow_fields.dart';
import 'package:business/wyrm/mappers/values.dart';
import 'package:fake_async/fake_async.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/field_id.dart';
import 'package:models/field_label.dart';
import 'package:models/field_word.dart';
import 'package:models/flow_block.dart';
import 'package:models/flow_draft.dart';
import 'package:models/flow_edge.dart';
import 'package:models/json_value.dart';
import 'package:models/live_value.dart';
import 'package:models/node_type.dart';
import 'package:models/param_spec.dart';
import 'package:models/port_end.dart';
import 'package:models/port_type.dart';
import 'package:models/quality.dart' as m;
import 'package:wyrm_client/wyrm_client.dart';

import 'support/block_types.dart';
import 'support/fake_clock.dart';
import 'support/fake_wyrm.dart';
import 'support/field_tags.dart';

// The catalog as `dataflows` ▸ `node_types` answers today
// (crates/wyrm-flow/src/catalog.rs), trimmed to what the tests read.
final List<Map<String, Object>> today = [
  {
    'type': 'scale',
    'category': 'Math',
    'inputs': [
      'in',
      'in.input_min',
      'in.input_max',
      'in.output_min',
      'in.output_max',
    ],
    'outputs': ['out', 'input_out_of_range'],
    'params': [
      {'name': 'k', 'type': 'number'},
      {'name': 'b', 'type': 'number'},
      {'name': 'input_min', 'type': 'number'},
      {'name': 'input_max', 'type': 'number'},
      {'name': 'output_min', 'type': 'number'},
      {'name': 'output_max', 'type': 'number'},
    ],
  },
  {
    'type': 'modulo',
    'category': 'Math',
    'inputs': ['in', 'in.modulo'],
    'outputs': ['quotient', 'remainder'],
    'params': [
      {'name': 'modulo', 'type': 'number'},
    ],
  },
  {
    'type': 'latch',
    'category': 'Logic',
    'inputs': ['in', 'reset'],
    'outputs': ['out'],
    'params': [
      {
        'name': 'reset',
        'type': 'string',
        'choices': ['manual', 'auto'],
        'default': 'manual',
      },
    ],
  },
  {
    'type': 'if',
    'category': 'Logic',
    'inputs': ['in.then', 'in.else'],
    'outputs': ['out'],
    'dyn_inputs': {
      'param': 'inputs',
      'prefix': 'in.',
      'default': ['0', '1'],
    },
    'params': [
      {
        'name': 'op',
        'type': 'string',
        'choices': ['=', 'and', 'or', '>', '<', '>=', '<='],
        'default': '=',
      },
      {'name': 'then', 'type': 'dynamic'},
      {'name': 'else', 'type': 'dynamic'},
      {'name': 'inputs', 'type': 'array'},
    ],
  },
  {
    'type': 'add',
    'category': 'Math',
    'inputs': <String>[],
    'outputs': ['out'],
    'dyn_inputs': {
      'param': 'inputs',
      'prefix': 'in.',
      'default': ['0', '1'],
    },
    'params': [
      {'name': 'inputs', 'type': 'array'},
    ],
  },
  {
    'type': 'subscribe',
    'category': 'Sources',
    'inputs': <String>[],
    'outputs': ['out'],
    'params': [
      {'name': 'key', 'type': 'string', 'required': true},
    ],
  },
  {
    'type': 'publish',
    'category': 'Outputs',
    'inputs': ['in'],
    'outputs': <String>[],
    'params': [
      {'name': 'node', 'type': 'string', 'required': true},
      {'name': 'meta', 'type': 'map'},
    ],
  },
  {
    'type': 'set',
    'category': 'Outputs',
    'inputs': ['in'],
    'outputs': <String>[],
    'params': [
      {'name': 'path', 'type': 'string', 'required': true},
      {
        'name': 'on',
        'type': 'string',
        'choices': ['change', 'any'],
        'default': 'change',
      },
    ],
  },
];

Map<String, NodeType> catalog(List<Map<String, Object>> raw) => {
  for (final t in raw)
    t['type']! as String: nodeTypeOf(Value.from(t)).orWarn('test')!,
};

FlowBlock block(
  String id,
  String type, [
  Map<String, Object?> cfg = const {},
]) => FlowBlock(id: id, type: bt(type), cfg: cfg.lock);

List<String> labels(List<FlowField> f) => [for (final x in f) x.label.tag];

List<String> names(List<FlowField> f) => [for (final x in f) x.name];

void main() {
  final types = catalog(today);

  group("fields from today's catalog", () {
    test('map (spec 06 0.2.44): row, index, label and a column.<c> output '
        'per name of columns', () {
      final map = catalog([
        {
          'type': 'map',
          'category': 'Progress',
          'description': 'Inside an own block that a repeat runs.',
          'inputs': <String>[],
          'outputs': ['row', 'index', 'label'],
          'dyn_outputs': {
            'param': 'columns',
            'prefix': 'column.',
            'default': <String>[],
          },
          'params': [
            {'name': 'columns', 'type': 'array', 'required': false},
          ],
        },
      ])['map']!;
      final none = fieldsOf(map, block('m', 'map'));
      expect(
        [for (final f in none) ?f.outPort],
        ['row', 'index', 'label'],
      );
      final two = fieldsOf(
        map,
        block('m', 'map', {
          'columns': ['kw', 'zone'],
        }),
      );
      expect(
        [for (final f in two) ?f.outPort],
        containsAllInOrder(['column.kw', 'column.zone']),
      );
      expect([for (final f in two) ?f.inPort], isEmpty, reason: 'no inputs');
    });

    test('scale, linear: in · k · b · out; the range fields are not shown', () {
      final b = block('scale1', 'scale');
      final rows = rowsOf(types['scale'], b);
      expect(names(rows), ['in', 'k', 'b', 'out']);
      expect(labels(rows), ['#input', '#factor', '#offset', '#output']);
      final all = fieldsOf(types['scale'], b);
      expect(names(all), isNot(contains('input_min')));
      expect(names(all), isNot(contains('input_out_of_range')));
      final k = all.firstWhere((f) => f.name == 'k');
      expect(k.inPort, isNull, reason: 'no in.k: no left port');
      expect(k.outPort, 'k', reason: 'its echo output');
      final input = all.firstWhere((f) => f.name == 'in');
      expect((input.inPort, input.outPort), ('in', 'in'));
      final out = all.firstWhere((f) => f.name == 'out');
      expect((out.inPort, out.outPort), (null, 'out'));
    });

    test('scale, range: told by a range parameter or a wire into one', () {
      final b = block('scale1', 'scale', {'input_max': 4095});
      final rows = rowsOf(types['scale'], b);
      expect(names(rows), [
        'in',
        'input_min',
        'input_max',
        'output_min',
        'output_max',
        'out',
        'input_out_of_range',
      ]);
      expect(labels(rows), [
        '#input',
        'Input min',
        'Input max',
        'Output min',
        'Output max',
        '#output',
        '#inputOutOfRange',
      ]);
      final min = rows.firstWhere((f) => f.name == 'input_min');
      expect((min.inPort, min.outPort), ('in.input_min', 'input_min'));
      expect(formOf(b, const [])!.id, BlockFormId.range);

      final wired = block('scale2', 'scale');
      const e = FlowEdge(
        from: 'c',
        fromPort: 'out',
        to: 'scale2',
        toPort: 'in.output_max',
      );
      expect(formOf(wired, const [e])!.id, BlockFormId.range);
      expect(formOf(wired, const [])!.id, BlockFormId.linear);
    });

    test('scale with both forms in its config shows both', () {
      final b = block('s', 'scale', {'k': 2, 'input_max': 10});
      expect(names(rowsOf(types['scale'], b)), contains('k'));
      expect(names(rowsOf(types['scale'], b)), contains('input_max'));
    });

    test('modulo reads Input · Modulo · Quotient · Remainder', () {
      final rows = rowsOf(types['modulo'], block('m', 'modulo'));
      expect(names(rows), ['in', 'modulo', 'quotient', 'remainder']);
      expect(labels(rows), ['#input', 'Modulo', 'Quotient', 'Remainder']);
    });

    test('latch: the input reset echoes, the parameter reset does not', () {
      final f = fieldsOf(types['latch'], block('l', 'latch'));
      final param = f.firstWhere((x) => x.kind == FieldKind.param);
      final input = f.firstWhere((x) => x.inPort == 'reset');
      expect(param.outPort, isNull, reason: 'the input took the name');
      expect(input.outPort, 'reset', reason: 'catalog.rs echoes: inputs first');
      expect(param.inPort, isNull, reason: 'no in.reset');
      expect((input.label.tag, param.label.tag), ('Reset', '#resetMode'));
    });

    test('if: op, the variable inputs by number, then, else, out', () {
      // Then and else are trailing parameters: after the inputs.
      final b = block('if1', 'if', {'op': '>'});
      final rows = rowsOf(types['if'], b);
      expect(names(rows), ['op', 'in.0', 'in.1', 'then', 'else', 'out']);
      expect(labels(rows), [
        '#operation',
        '#input 1',
        '#input 2',
        'Then',
        'Else',
        '#output',
      ]);
      final zero = rows.firstWhere((f) => f.name == 'in.0');
      expect((zero.inPort, zero.outPort), ('in.0', 'in.0'));
      final v = variadicOf(types['if'], b)!;
      expect(v.names, ['0', '1']);
      expect((v.min, v.next), (2, '2'));
    });

    test('a tree point reads its name; publish and set take no echo', () {
      final sub = rowsOf(
        types['subscribe'],
        block('level', 'subscribe', {'key': 'downstream/modbus/tank/level'}),
      );
      expect(labels(sub), ['level'], reason: 'a point keeps its own name');
      expect((sub.single.inPort, sub.single.outPort), (null, 'out'));

      final pub = rowsOf(
        types['publish'],
        block('p', 'publish', {'node': 'x'}),
      );
      expect(labels(pub), ['#valueName', '#value']);
      expect(pub.every((f) => f.outPort == null), isTrue);
      expect(pub.first.inPort, isNull, reason: 'the engine has no in.node');

      final set = rowsOf(
        types['set'],
        block('s', 'set', {'path': 'downstream/plc/fan', 'on': 'change'}),
      );
      expect(labels(set), ['fan'], reason: 'its config is in the inspector');
      expect((set.single.inPort, set.single.outPort), ('in', 'in'));
    });

    test('block height follows the rows and the − / + row', () {
      expect(
        blockHeight(types['modulo'], block('m', 'modulo')),
        32 + 6 + 4 * 28 + 8,
      );
      expect(
        blockHeight(types['add'], block('a', 'add')),
        32 + 6 + 3 * 28 + 8 + 38,
      );
    });
  });

  group('labels', () {
    test('sentence case, a unit in brackets, no colon', () {
      expect(humanize('input_min'), 'Input min');
      expect(humanize('input_out_of_range'), 'Input out of range');
      expect(humanize('size_s'), 'Size (s)');
      expect(humanize('period_ms'), 'Period (ms)');
      expect(humanize('return_delay_s'), 'Return delay (s)');
      expect(humanize('on_change'), 'On change');
    });

    test('overrides, per type first; numbered inputs from 1', () {
      expect(
        fieldLabel(
          bt('scale'),
          'k',
          spec: const ParamSpec(name: 'k', key: BlockCfgKey.k),
        ).tag,
        '#factor',
      );
      expect(
        fieldLabel(
          bt('subscribe'),
          'key',
          spec: const ParamSpec(name: 'key', key: BlockCfgKey.key),
        ).tag,
        '#point',
      );
      expect(
        fieldLabel(
          bt('liveliness'),
          'key',
          spec: const ParamSpec(name: 'key', key: BlockCfgKey.key),
        ).tag,
        '#node',
      );
      expect(
        fieldLabel(
          bt('scale'),
          'b',
          spec: const ParamSpec(name: 'b', key: BlockCfgKey.b),
        ).tag,
        '#offset',
      );
      expect(fieldLabel(bt('scale'), 'in', port: EnginePort.in_).tag, '#input');
      expect(
        fieldLabel(bt('scale'), 'out', port: EnginePort.out).tag,
        '#output',
      );
      expect(
        fieldLabel(
          bt('latch'),
          'reset',
          spec: const ParamSpec(name: 'reset', key: BlockCfgKey.reset),
        ).tag,
        '#resetMode',
      );
      expect(fieldLabel(bt('stopwatch'), 'reset').tag, 'Reset');
      expect(
        fieldLabel(
          bt('set'),
          'on',
          spec: const ParamSpec(name: 'on', key: BlockCfgKey.on),
        ).tag,
        '#writeOn',
      );
      expect(
        fieldLabel(
          bt('invoke'),
          'on',
          spec: const ParamSpec(name: 'on', key: BlockCfgKey.on),
        ).tag,
        '#runOn',
      );
      expect(fieldLabel(bt('round'), 'in.precision').tag, 'Precision');
      expect(fieldLabel(bt('add'), 'in.0', variable: true).tag, '#input 1');
      expect(fieldLabel(bt('add'), 'in.1', variable: true).tag, '#input 2');
      expect(
        fieldLabel(bt('expression'), 'in.temp', variable: true).tag,
        'temp',
        reason: 'a variable keeps the name the user gave it',
      );
    });

    test("the catalog's own display wins", () {
      expect(
        fieldLabel(
          bt('window'),
          'size_s',
          spec: const ParamSpec(name: 'size_s', display: 'Window'),
        ).tag,
        'Window',
      );
    });
  });

  group('binding refusals', () {
    final d = FlowDraft(
      id: 'x',
      blocks: {
        'c': block('c', 'subscribe', {'key': 'downstream/a/b'}),
        'm': block('m', 'modulo'),
        'l': block('l', 'latch'),
        's': block('s', 'scale'),
        'add': block('add', 'add'),
      }.lock,
      edges: const [
        FlowEdge(from: 'c', fromPort: 'out', to: 'm', toPort: 'in'),
        FlowEdge(from: 'm', fromPort: 'quotient', to: 'add', toPort: 'in.0'),
      ].lock,
    );
    FlowField field(String b, String name) => fieldsOf(
      types[d.blocks[b]!.type.wire],
      d.blocks[b]!,
      edges: d.edges,
    ).firstWhere((f) => f.name == name);
    Refused? refuse(String from, String port, String to, String name) =>
        bindRefusal(
          byType(types),
          d,
          fromBlock: from,
          fromPort: port,
          toBlock: to,
          to: field(to, name),
        );

    test('an output, a parameter with no port, the same block', () {
      expect(
        refuse('c', 'out', 'm', 'remainder'),
        const Refused(BindRefusal.output),
      );
      expect(refuse('c', 'out', 's', 'k'), const Refused(BindRefusal.noInput));
      expect(
        refuse('m', 'quotient', 'm', 'modulo'),
        const Refused(BindRefusal.self),
      );
      expect(refuse('c', 'out', 's', 'in'), isNull);
    });

    test('types that do not fit; any fits all', () {
      final typed = catalog([
        {
          'type': 'latch',
          'inputs': ['in', 'reset'],
          'outputs': ['out'],
          'port_types': {'in': 'bool', 'reset': 'bool', 'out': 'bool'},
          'params': <Object>[],
        },
        {
          'type': 'modulo',
          'inputs': ['in', 'in.modulo'],
          'outputs': ['quotient', 'remainder'],
          'port_types': {'quotient': 'number', 'in': 'number'},
          'params': [
            {'name': 'modulo', 'type': 'number', 'port': 'in.modulo'},
          ],
        },
      ]);
      final to = fieldsOf(
        typed['latch'],
        d.blocks['l']!,
      ).firstWhere((f) => f.name == 'in');
      expect(
        bindRefusal(
          byType(typed),
          d,
          fromBlock: 'm',
          fromPort: 'quotient',
          toBlock: 'l',
          to: to,
        ),
        const Refused(
          BindRefusal.type,
          from: PortType.number,
          to: PortType.boolean,
        ),
      );
      expect(
        bindRefusal(
          byType(typed),
          d,
          fromBlock: 'm',
          fromPort: 'modulo',
          toBlock: 'l',
          to: to,
        ),
        const Refused(
          BindRefusal.type,
          from: PortType.number,
          to: PortType.boolean,
        ),
        reason: "a parameter's echo has the parameter's type",
      );
    });

    test('a loop is refused unless a delay breaks it', () {
      expect(
        refuse('add', 'out', 'm', 'modulo'),
        const Refused(BindRefusal.loop),
        reason: 'm → add → m',
      );
      final withDelay = d.copyWith(
        blocks: d.blocks.add('dl', block('dl', 'delay', {'ms': 10})),
      );
      const dl = FlowField(
        id: FieldId.input('in'),
        name: 'in',
        label: FieldLabel.word(FieldWord.input),
        kind: FieldKind.input,
        inPort: 'in',
      );
      expect(
        bindRefusal(
          byType(types),
          withDelay,
          fromBlock: 'add',
          fromPort: 'out',
          toBlock: 'dl',
          to: dl,
        ),
        isNull,
      );
    });

    test('a picked-up wire is left out of the loop check', () {
      // add.in.0 ← m.quotient moved to m.modulo would loop through itself
      // only if the edge stayed.
      expect(
        bindRefusal(
          byType(types),
          d,
          fromBlock: 'add',
          fromPort: 'out',
          toBlock: 'm',
          to: field('m', 'modulo'),
          replacing: d.edges.firstWhere(
            (e) => e.target == PortEnd('add', 'in.0'),
          ),
        ),
        isNull,
      );
    });
  });

  group('fields with ADR 0038 in the catalog', () {
    final adr = catalog([
      {
        'type': 'scale',
        'inputs': ['in', 'in.lo'],
        'outputs': ['out'],
        'echo_inputs': false,
        'port_types': {'in': 'number', 'out': 'number'},
        'params': [
          {'name': 'lo', 'type': 'number', 'port': 'in.lo', 'default': 0},
          {'name': 'k', 'type': 'number', 'default': 1, 'echo': false},
        ],
      },
    ]);

    test('port, echo, typed default and echo_inputs are read', () {
      final t = adr['scale']!;
      expect(t.echoInputs, isFalse);
      expect(t.portTypes['in'], PortType.number);
      final f = fieldsOf(t, block('s', 'scale'));
      final lo = f.firstWhere((x) => x.name == 'lo');
      final k = f.firstWhere((x) => x.name == 'k');
      final input = f.firstWhere((x) => x.name == 'in');
      expect((lo.inPort, lo.outPort), ('in.lo', 'lo'));
      expect(k.outPort, isNull, reason: 'echo: false');
      expect(k.onBlock, isTrue, reason: 'it has a default to show');
      expect(input.outPort, isNull, reason: 'echo_inputs: false');
      final v = fieldValue(
        block('s', 'scale'),
        k,
        const FlowDraft(id: 'x'),
        (_) => null,
      );
      expect(v.text, '1', reason: 'the typed default');
    });
  });

  group('values', () {
    final b = block('scale1', 'scale', {'input_max': 4095});
    final t = types['scale'];
    FlowField f(String l) => fieldsOf(t, b).firstWhere((x) => x.name == l);
    final live = <String, LiveValue>{
      portKey(PortSide.input, 'scale1', 'in'): LiveValue(
        time: DateTime(2026),
        value: plainValueOf(3790),
        quality: m.Quality.bad,
      ),
      portKey(PortSide.output, 'scale1', 'out'): LiveValue(
        time: DateTime(2026),
        value: plainValueOf(92.554),
      ),
      portKey(PortSide.input, 'scale1', 'in.input_max'): LiveValue(
        time: DateTime(2026),
        value: plainValueOf(4000),
      ),
    };
    final unbound = FlowDraft(id: 'x', blocks: {'scale1': b}.lock);
    final bound = unbound.copyWith(
      edges: [
        const FlowEdge(
          from: 'c',
          fromPort: 'out',
          to: 'scale1',
          toPort: 'in.input_max',
        ),
      ].lock,
    );

    test('a typed parameter shows its value, an output its sample', () {
      expect(fieldValue(b, f('input_max'), unbound, live.get).text, '4095');
      expect(fieldValue(b, f('input_min'), unbound, live.get).text, '');
      expect(fieldValue(b, f('out'), unbound, live.get).text, '92.554');
      final input = fieldValue(b, f('in'), unbound, live.get);
      expect((input.text, input.bad), ('3790', true));
    });

    test('a bound field shows the value that comes in, not the typed one', () {
      final v = fieldValue(b, f('input_max'), bound, live.get);
      expect((v.text, v.bound, v.live), ('4000', true, true));
      // Nothing known yet: nothing, not the typed 4095 the binding replaces.
      final none = fieldValue(b, f('input_max'), bound, (_) => null);
      expect((none.text, none.bound), ('', true));
    });
  });

  group('binding in the definition', () {
    late FakeWyrmApi api;
    late Store<AppState> s;

    final def = Value.from({
      'id': 'tank',
      'version': 2,
      'nodes': {
        'c': {'type': 'scale', 'input_max': 100},
        'sum': {'type': 'add'},
        'gate': {'type': 'scale', 'input_max': 10},
      },
      'edges': <Object>[],
    });

    setUp(() async {
      final login = FakeLogin();
      api = login.session.api;
      s = fakeStore(login: login);
      await s.dispatchAndWait(SetGatewayAction('http://g'));
      await s.dispatchAndWait(SetUserAction('admin'));
      await s.dispatchAndWait(SetPasswordAction('pw'));
      await s.dispatchAndWait(LogInAction());
      api
        ..invokes['wy/central/dataflows ▸ node_types'] = [Value.from(today)]
        ..invokes['wy/central/dataflows/tank ▸ history'] = [
          Value.from([toDart(def)]),
        ]
        ..invokes['wy/central/dataflows ▸ validate'] = [
          Value.from({'ok': true}),
        ];
      await s.dispatchAndWait(LoadFlowAction('tank'));
    });

    List<List<String>> edges() => [
      for (final e
          in (toDart(defOf(s.state.flowEditor.draft!, 3))! as Map)['edges']
              as List)
        [for (final x in e as List) x as String],
    ];

    test('a parameter feeds another field through its echo output', () {
      s.dispatchSync(ConnectPortsAction('c', 'input_max', 'sum', 'in.0'));
      expect(edges(), [
        ['c.input_max', 'sum.in.0'],
      ]);
      expect(s.state.flowEditor.dirty, isTrue);
    });

    test('unbinding keeps the last value as the typed value', () {
      s
        ..dispatchSync(ConnectPortsAction('c', 'out', 'gate', 'in.input_max'))
        ..dispatchSync(
          DisconnectEdgeAction(
            'gate',
            'in.input_max',
            param: 'input_max',
            keep: JsonValue.of(42),
          ),
        );
      expect(edges(), isEmpty);
      expect(s.state.flowEditor.draft!.blocks['gate']!.cfg['input_max'], 42);
    });

    test(
      'binding an input that has a wire replaces it: one wire per input',
      () {
        s
          ..dispatchSync(ConnectPortsAction('c', 'out', 'gate', 'in'))
          ..dispatchSync(ConnectPortsAction('sum', 'out', 'gate', 'in'));
        expect(edges(), [
          ['sum.out', 'gate.in'],
        ]);
        s.dispatchSync(ConnectPortsAction('gate', 'out', 'gate', 'in'));
        expect(edges(), [
          ['sum.out', 'gate.in'],
        ], reason: 'a block does not feed itself');
      },
    );

    test('a picked-up wire moves to another input and keeps its source', () {
      FlowEdge into(String to, String port) => s.state.flowEditor.draft!.edges
          .firstWhere((e) => e.to == to && e.toPort == port);
      s
        ..dispatchSync(ConnectPortsAction('c', 'out', 'gate', 'in.input_max'))
        ..dispatchSync(ConnectPortsAction('sum', 'out', 'gate', 'in'))
        ..dispatchSync(
          RebindEdgeAction(
            into('gate', 'in.input_max'),
            'gate',
            'in',
            param: 'input_max',
            keep: JsonValue.of(7),
          ),
        );
      expect(edges(), [
        ['c.out', 'gate.in'],
      ], reason: 'the wire it lands on is replaced');
      expect(
        s.state.flowEditor.draft!.blocks['gate']!.cfg['input_max'],
        7,
        reason: 'the input it left keeps its last value',
      );

      s.dispatchSync(RebindEdgeAction(into('gate', 'in'), 'sum', 'in.1'));
      expect(edges(), [
        ['c.out', 'sum.in.1'],
      ]);
      s.dispatchSync(RebindEdgeAction(into('sum', 'in.1'), 'c', 'in'));
      expect(edges(), [
        ['c.out', 'sum.in.1'],
      ], reason: 'not into its own source');
    });

    test('a scale switched to linear loses its range, wires and all', () {
      s
        ..dispatchSync(ConnectPortsAction('sum', 'out', 'c', 'in.output_max'))
        ..dispatchSync(
          ConnectPortsAction('c', 'input_out_of_range', 'gate', 'in'),
        )
        ..dispatchSync(ConnectPortsAction('c', 'out', 'sum', 'in.0'))
        ..dispatchSync(SetBlockFormAction('c', BlockFormId.linear));
      final c = s.state.flowEditor.draft!.blocks['c']!;
      expect(c.cfg.containsKey('input_max'), isFalse);
      expect(edges(), [
        ['c.out', 'sum.in.0'],
      ]);
      expect(
        formOf(c, s.state.flowEditor.draft!.edges)!.id,
        BlockFormId.linear,
      );
    });

    test('a scale switched to range writes the range and drops k and b', () {
      s
        ..dispatchSync(SetBlockParamAction('gate', 'k', const JsonNumber(2)))
        ..dispatchSync(SetBlockFormAction('gate', BlockFormId.linear))
        ..dispatchSync(ConnectPortsAction('gate', 'k', 'sum', 'in.0'));
      expect(s.state.flowEditor.draft!.blocks['gate']!.cfg['k'], 2);
      s.dispatchSync(SetBlockFormAction('gate', BlockFormId.range));
      final g = s.state.flowEditor.draft!.blocks['gate']!;
      expect(g.cfg.containsKey('k'), isFalse);
      expect(edges(), isEmpty, reason: "k's echo goes with it");
      expect(
        formOf(g, const [])!.id,
        BlockFormId.range,
        reason: 'the definition says it, with no wire',
      );
    });

    test('− and + change the inputs and drop the wires of the one removed', () {
      s
        ..dispatchSync(ResizeInputsAction('sum', add: true))
        ..dispatchSync(ConnectPortsAction('c', 'out', 'sum', 'in.2'))
        ..dispatchSync(ConnectPortsAction('sum', 'in.2', 'gate', 'in'));
      expect(s.state.flowEditor.draft!.blocks['sum']!.cfg['inputs'], [
        '0',
        '1',
        '2',
      ]);
      expect(edges(), hasLength(2));

      s.dispatchSync(ResizeInputsAction('sum', add: false));
      expect(s.state.flowEditor.draft!.blocks['sum']!.cfg['inputs'], [
        '0',
        '1',
      ]);
      expect(edges(), isEmpty, reason: 'into in.2 and out of its echo');

      s.dispatchSync(ResizeInputsAction('sum', add: false));
      expect(
        s.state.flowEditor.draft!.blocks['sum']!.cfg['inputs'],
        ['0', '1'],
        reason: "not below the type's two",
      );
    });

    test('a loaded flow equals its deployed version until edited', () async {
      final ed = s.state.flowEditor;
      expect(defOf(ed.draft!, 0), defOf(ed.deployed!, 0));
      s.dispatchSync(ResizeInputsAction('sum', add: true));
      final now = s.state.flowEditor;
      expect(defOf(now.draft!, 0) == defOf(now.deployed!, 0), isFalse);

      // Reopening the same flow keeps the draft.
      await s.dispatchAndWait(LoadFlowAction('tank'));
      expect(
        s.state.flowEditor.draft!.blocks['sum']!.cfg['inputs'],
        ['0', '1', '2'],
      );
    });

    test("the editor follows the flow's watch while it is open", () async {
      api.streamed.add('wy/central/dataflows/tank ▸ watch');
      s.dispatchSync(WatchFlowAction('tank'));
      await Future<void>.delayed(Duration.zero);
      expect(
        api.calls.where((c) => c.action == 'watch').single.args,
        Value.from({'max_hz': 10}),
        reason: 'the rate asked: 10 rows a second',
      );
      s.dispatchSync(WatchFlowAction(null));
    });
  });

  group('the watch service', () {
    // Every test of the service runs on a clock the test owns
    // (`onFakeClock`): its waits are timers, and a busy machine made the
    // ones counted on the real clock fail.
    late FakeWyrmApi api;
    late _Listener heard;
    late FlowWatchService svc;
    const id = 'wy/central/dataflows/tank ▸ watch';

    setUp(() {
      api = FakeWyrmApi()..streamed.add(id);
      heard = _Listener();
      svc = FlowWatchService(
        listener: heard,
        flushEvery: const Duration(milliseconds: 1),
        retryFirst: const Duration(milliseconds: 5),
        retryMax: const Duration(milliseconds: 20),
      )..attach(api);
    });

    tearDown(() => svc.dispose());

    Future<void> settle([int ms = 20]) =>
        Future<void>.delayed(Duration(milliseconds: ms));

    test(
      'a snapshot, then a change, batched',
      onFakeClock(() async {
        svc.follow('wy/central/dataflows/tank');
        await settle();
        heard.batches.clear();
        api.opened[id]!.single
          ..add(
            Value.from({
              't': 1700000000000000,
              'snapshot': true,
              'nodes': {
                'scale1': {
                  'in': {
                    'in': [3790, 0],
                  },
                  'out': {
                    'out': [92.6, 'good'],
                  },
                  'params': {'input_max': 4095},
                },
              },
            }),
          )
          ..add(
            Value.from({
              't': 1700000000100000,
              'snapshot': false,
              'nodes': {
                'scale1': {
                  'in': {
                    'in': [3800, 2],
                  },
                },
              },
            }),
          );
        await settle();
        expect(heard.batches, hasLength(1), reason: 'one flush for both rows');
        final (changed, reset) = heard.batches.single;
        expect(reset, isTrue);
        expect(changed['in:scale1.in']!.value.raw, 3800);
        expect(changed['in:scale1.in']!.quality, m.Quality.bad);
        expect(changed['out:scale1.out']!.value.raw, 92.6);
        expect(changed['param:scale1.input_max']!.value.raw, 4095);
      }),
    );

    test(
      'an end opens it again; a heartbeat changes nothing',
      onFakeClock(() async {
        svc.follow('wy/central/dataflows/tank');
        await settle(2);
        final first = api.opened[id]!.single
          ..add(Value.from({'t': 1, 'nodes': <String, Object>{}}));
        await first.close();
        await settle(30);
        expect(api.opened[id], hasLength(2));
        expect(heard.batches.where((b) => b.$1.isNotEmpty), isEmpty);
      }),
    );

    test(
      'a redeploy drops the values and opens it again',
      onFakeClock(() async {
        svc.follow('wy/central/dataflows/tank');
        await settle(2);
        heard.batches.clear();
        final first = api.opened[id]!.single
          ..add(Value.from({'t': 1, 'redeployed': 3}));
        await first.close();
        await settle(30);
        expect(heard.batches.any((b) => b.$2), isTrue);
        expect(heard.redeployed, [3]);
        expect(api.opened[id], hasLength(2));
      }),
    );

    test(
      'a broker without the action is not asked again, quietly',
      onFakeClock(() async {
        api.streamed.remove(id);
        api.errors[id] = WyrmException.of(
          Status.notSupported,
          'wy/central/dataflows/tank/~act/watch',
        );
        svc.follow('wy/central/dataflows/tank');
        await settle(40);
        expect(api.calls.where((c) => c.action == 'watch'), hasLength(1));
        expect(svc.refused, isTrue);
        expect(heard.refused, [Status.notSupported]);
      }),
    );

    test(
      'a refusal of rights is told, and not asked again',
      onFakeClock(() async {
        api.streamed.remove(id);
        api.errors[id] = WyrmException.of(Status.permissionDenied, '');
        svc.follow('wy/central/dataflows/tank');
        await settle(40);
        expect(api.calls.where((c) => c.action == 'watch'), hasLength(1));
        expect(heard.refused, [Status.permissionDenied]);
      }),
    );

    test(
      'busy is tried again',
      onFakeClock(() async {
        api.streamed.remove(id);
        api.errors[id] = WyrmException.of(Status.busy, '');
        svc.follow('wy/central/dataflows/tank');
        await settle(40);
        expect(
          api.calls.where((c) => c.action == 'watch').length,
          greaterThan(1),
        );
        expect(heard.refused, isEmpty);
      }),
    );

    test(
      'only(nodes): opened again with them; the values stay until its '
      'snapshot (spec 06 0.2.44)',
      onFakeClock(() async {
        svc.follow('wy/central/dataflows/tank');
        await settle();
        heard.batches.clear();
        expect(svc.only(['r/3', 'r'].lock), isTrue);
        expect(svc.only(['r/3', 'r'].lock), isFalse, reason: 'the same ones');
        await settle();
        expect(
          api.calls.where((c) => c.action == 'watch').last.args,
          Value.from({
            'max_hz': 10,
            'nodes': ['r/3', 'r'],
          }),
        );
        expect(heard.batches, isEmpty, reason: 'the values held stay');
        api.opened[id]!.last.add(
          Value.from({
            't': 1,
            'snapshot': true,
            'nodes': {
              'r/3/call': {
                'out': {'ok': 1},
              },
            },
          }),
        );
        await settle();
        expect(heard.batches.single.$2, isTrue, reason: 'its snapshot resets');
        svc.follow('wy/central/dataflows/tank');
        expect(svc.nodes, isEmpty, reason: 'follow shows every node again');
      }),
    );

    test(
      "gone drops the nodes' values, before a value of this row",
      onFakeClock(() async {
        svc.follow('wy/central/dataflows/tank');
        await settle();
        heard
          ..batches.clear()
          ..gone.clear();
        api.opened[id]!.single
          ..add(
            Value.from({
              't': 1,
              'nodes': {
                'r/3/call': {
                  'out': {'ok': 1},
                },
                'r/4/call': {
                  'out': {'ok': 2},
                },
              },
            }),
          )
          ..add(
            Value.from({
              't': 2,
              'gone': ['r/3/call'],
            }),
          );
        await settle();
        final (changed, reset) = heard.batches.single;
        expect(reset, isFalse);
        expect(changed.keys, ['out:r/4/call.ok']);
        expect(heard.gone.single, {'r/3/call'});
      }),
    );

    test(
      'a broker that refuses one row drops the values and says so; all '
      'of the flow is followed again after',
      onFakeClock(() async {
        svc.follow('wy/central/dataflows/tank');
        await settle();
        heard.batches.clear();
        api.streamed.remove(id);
        api.errors[id] = WyrmException.of(Status.invalidParameter, '');
        svc.only(['r/3', 'r'].lock);
        await settle();
        expect(heard.refused, [Status.invalidParameter]);
        expect(heard.batches.single.$2, isTrue, reason: 'nothing stale stays');
        api
          ..errors.remove(id)
          ..streamed.add(id);
        svc.only(const IListConst([]));
        await settle();
        expect(heard.refused, [Status.invalidParameter, null]);
        expect(svc.refused, isFalse);
      }),
    );

    test('a redeploy opens the stream again at once: no wait, and not '
        'again when the old stream ends', () {
      fakeAsync((time) {
        // The waits of the app, on a clock the test owns.
        final svc = FlowWatchService(listener: heard)..attach(api);
        expect(svc.retryFirst, const Duration(seconds: 1));
        svc.follow('wy/central/dataflows/tank');
        time.flushMicrotasks();
        final first = api.opened[id]!.single
          ..add(
            Value.from({'t': 1, 'snapshot': true, 'nodes': <String, Object>{}}),
          )
          ..add(Value.from({'t': 2, 'redeployed': 3}));
        time.flushMicrotasks();
        expect(heard.redeployed, [3]);
        expect(api.opened[id], hasLength(2), reason: 'at once: no time went');
        expect(first.hasListener, isFalse, reason: 'the old stream is let go');
        unawaited(first.close());
        time.elapse(const Duration(seconds: 5));
        expect(api.opened[id], hasLength(2), reason: 'opened once');
        // The new version's snapshot replaces the values dropped.
        api.opened[id]!.last.add(
          Value.from({
            't': 3,
            'snapshot': true,
            'nodes': {
              'scale1': {
                'out': {
                  'out': [7, 0],
                },
              },
            },
          }),
        );
        time.elapse(svc.flushEvery);
        expect(heard.batches.last.$1['out:scale1.out']!.value.raw, 7);
        unawaited(svc.dispose());
        time.flushMicrotasks();
      });
    });

    test('a stream that says only `redeployed` waits like any other', () {
      fakeAsync((time) {
        final svc = FlowWatchService(listener: heard)
          ..attach(api)
          ..follow('wy/central/dataflows/tank');
        time.flushMicrotasks();
        api.opened[id]!.single.add(Value.from({'t': 1, 'redeployed': 3}));
        time.flushMicrotasks();
        expect(api.opened[id], hasLength(1), reason: 'not in a loop');
        time.elapse(const Duration(milliseconds: 999));
        expect(api.opened[id], hasLength(1));
        time.elapse(const Duration(milliseconds: 1));
        expect(api.opened[id], hasLength(2), reason: 'after `retryFirst`');
        unawaited(svc.dispose());
        time.flushMicrotasks();
      });
    });

    test('an end at the ttl still waits `retryFirst` (1 s)', () {
      fakeAsync((time) {
        final svc = FlowWatchService(listener: heard)
          ..attach(api)
          ..follow('wy/central/dataflows/tank');
        time.flushMicrotasks();
        final first = api.opened[id]!.single
          ..add(Value.from({'t': 1, 'nodes': <String, Object>{}}));
        unawaited(first.close());
        time.elapse(const Duration(milliseconds: 999));
        expect(api.opened[id], hasLength(1));
        time.elapse(const Duration(milliseconds: 1));
        expect(api.opened[id], hasLength(2));
        unawaited(svc.dispose());
        time.flushMicrotasks();
      });
    });

    test('a stream that fails at once backs off', () {
      // On a clock the test owns: counted against the real one, the
      // number of calls in 60 ms depended on how busy the machine was
      // (a late timer gave fewer than two, a late end of the wait more
      // than five).
      fakeAsync((time) {
        int asked() => api.calls.where((c) => c.action == 'watch').length;
        api.streamed.remove(id);
        api.errors[id] = WyrmException.of(Status.timeout, 'slow');
        svc.follow('wy/central/dataflows/tank');
        time.flushMicrotasks();
        expect(asked(), 1, reason: 'asked at once');
        // 10 ms, then 20, then never more than `retryMax` apart
        time.elapse(const Duration(milliseconds: 9));
        expect(asked(), 1);
        time.elapse(const Duration(milliseconds: 1));
        expect(asked(), 2, reason: 'again 10 ms after the first');
        time.elapse(const Duration(milliseconds: 19));
        expect(asked(), 2);
        time.elapse(const Duration(milliseconds: 1));
        expect(asked(), 3, reason: 'again 20 ms after the second');
        time.elapse(const Duration(milliseconds: 100));
        expect(asked(), 8, reason: 'every 20 ms from then on, never faster');
        svc.follow(null);
        time.elapse(const Duration(milliseconds: 100));
        expect(asked(), 8, reason: 'not asked once nothing is followed');
      });
    });
  });
}

class _Listener implements FlowWatchServiceListener {
  final batches = <(Map<String, LiveValue>, bool)>[];
  final gone = <Set<String>>[];
  final refused = <Status?>[];
  final redeployed = <int?>[];

  @override
  void onPorts(
    Map<String, LiveValue> changed, {
    required bool reset,
    Set<String> gone = const {},
  }) {
    batches.add((changed, reset));
    this.gone.add(gone);
  }

  @override
  void onRefused(Status? status) => refused.add(status);

  @override
  void onRedeployed(int? version) => redeployed.add(version);
}

extension on Map<String, LiveValue> {
  LiveValue? get(String k) => this[k];
}
