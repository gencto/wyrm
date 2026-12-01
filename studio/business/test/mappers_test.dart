import 'package:business/wyrm/decode/agent_task.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:business/wyrm/decode/link_info.dart';
import 'package:business/wyrm/decode/live_values.dart';
import 'package:business/wyrm/decode/package_info.dart';
import 'package:business/wyrm/decode/param_spec.dart';
import 'package:business/wyrm/decode/peers.dart';
import 'package:business/wyrm/decode/plain_value.dart';
import 'package:business/wyrm/mappers/node_info_mapper.dart';
import 'package:business/wyrm/mappers/value_text.dart';
import 'package:business/wyrm/mappers/values.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:logging/logging.dart';
import 'package:models/agent_task.dart';
import 'package:models/link_mode.dart';
import 'package:models/link_origin.dart';
import 'package:models/link_state.dart';
import 'package:models/package_kind.dart';
import 'package:models/peer.dart';
import 'package:models/peer_kind.dart';
import 'package:models/quarantine_entry.dart';
import 'package:models/task_state.dart';
import 'package:wyrm_client/wyrm_client.dart';

import 'support/agent_records.dart';

/// Every meta goes through CBOR once, as it arrives from a gateway.
NodeMeta wire(NodeMeta meta) {
  final w = CborWriter();
  meta.encode(w);
  return NodeMeta.decode(CborReader(w.takeBytes()));
}

// The shapes below are what the demo brokers answer (examples/demo/run.sh,
// 2026-11-08): edge `sys/links/modbus`, `downstream/*`, `sys/links` actions.
void main() {
  group('nodeInfoOf', () {
    test('a link node of downstream: a triangle, actions, a profile', () {
      final n = nodeInfoOf(
        'wy/edge/downstream',
        Child(
          'modbus',
          wire(
            NodeMeta(
              is_: const TText('wy:link'),
              hasNodes: true,
              attr: {'driver': const VStr('modbus')},
              actions: {'add_ip_connection': ActionMeta()},
            ),
          ),
        ),
      );

      expect(n.key, 'wy/edge/downstream/modbus');
      expect(n.name, 'modbus');
      expect(n.hasChildren, isTrue);
      expect(n.isAction, isTrue);
      expect(n.profile, 'wy:link');
      expect(n.type, isNull);
    });

    test('an interned profile code is its name (the tree icon reads it)', () {
      // edge `downstream/modbus` lists `is: {code: 6}`, `upstream/central`
      // `{code: 9}`, `downstream/mock/g0` `{code: 1}`.
      String? profile(int code) => nodeInfoOf(
        'wy/edge/downstream',
        Child('n', wire(NodeMeta(is_: TCode(code)))),
      ).profile;

      expect(
        [profile(6), profile(9), profile(1)],
        [
          'wy:link',
          'wy:broker',
          'wy:folder',
        ],
      );
    });

    test('a writable value: its type, unit, level and choices', () {
      final n = nodeInfoOf(
        'wy/central/sys',
        Child(
          'log_level',
          wire(
            NodeMeta(
              ty: TypeCode.enum_,
              writable: Writable.config,
              enumValues: ['info', 'debug'],
              unit: const TText('°C'),
              hasHistory: true,
            ),
          ),
        ),
      );

      expect(n.type, TypeCode.enum_);
      expect(n.writable, Perm.config);
      expect(n.choices, ['info', 'debug']);
      expect(n.unit, '°C');
      expect(n.hasChildren, isFalse, reason: 'no has_nodes: no triangle');
      expect(n.hasHistory, isTrue);
    });
  });

  group('linkInfoOf', () {
    test('reads driver and mode from attr, state from its code', () {
      final l = linkInfoOf(
        'modbus',
        wire(
          NodeMeta(
            is_: const TText('wy:link-def'),
            attr: {
              'rev': const VInt(1),
              'mode': const VStr('process'),
              'driver': const VStr('modbus'),
              'origin': const VStr('config'),
            },
          ),
        ),
        where: 'test',
        state: linkStateSampleOf(plainValueOf(2)).orWarn('test'),
      );

      expect(l.id, 'modbus');
      expect(l.driver, 'modbus');
      expect(l.mode, LinkMode.process);
      expect(l.state, LinkState.connected);
      expect(l.origin, LinkOrigin.config);
    });

    test('state codes follow wyrm-admin STATES', () {
      expect(
        [
          for (var i = 0; i < 6; i++)
            linkStateSampleOf(plainValueOf(i)).orWarn('test'),
        ],
        LinkState.values,
      );
      expect(linkStateSampleOf(plainValueOf(99)), isA<Invalid<LinkState>>());
      expect(
        linkStateSampleOf(plainValueOf('failed')),
        const Valid(LinkState.failed),
      );
    });

    test('an attribute it cannot read is left at its default and logged, '
        'the others stay', () {
      final warnings = <String>[];
      final sub = decodeLog.onRecord.listen((r) => warnings.add(r.message));
      addTearDown(sub.cancel);
      Logger.root.level = Level.ALL;
      final l = linkInfoOf(
        'x',
        NodeMeta(
          attr: {
            'mode': const VStr('teleport'),
            'origin': const VStr('moon'),
            'driver': const VInt(3),
            'package': const VStr('acme'),
          },
        ),
        where: 'sys/links/x',
      );
      expect(l.mode, LinkMode.embedded);
      expect(l.origin, LinkOrigin.config);
      expect(l.driver, '');
      expect(l.package, 'acme');
      expect(warnings, [
        'sys/links/x: link.driver: not a text',
        'sys/links/x: link.mode: not a known name',
        'sys/links/x: link.origin: not a known name',
      ]);
    });
  });

  test('quarantineEntryOf: a broker that waits, its relays and key', () {
    final read = quarantineEntryOf(
      'broker_plant',
      wire(
        NodeMeta(
          is_: const TText('wy:quarantine'),
          display: 'broker:plant',
          attr: {
            'kind': const VStr('broker'),
            'first_seen': const VInt(1794108760),
            'key': const VStr('ab12'),
            'via': const VStr('site_a, site_b'),
          },
        ),
      ),
    );

    expect(
      read,
      Valid<QuarantineEntry>(
        QuarantineEntry.broker(
          cn: 'broker:plant',
          node: 'broker_plant',
          firstSeen: DateTime.utc(2026, 11, 8, 3, 32, 40),
          via: const ['site_a', 'site_b'].lock,
          key: 'ab12',
        ),
      ),
    );
  });

  test('packageInfoOf', () {
    final p = packageInfoOf(
      'postgres-process',
      wire(
        NodeMeta(
          attr: {
            'version': const VStr('0.1.0'),
            'kind': const VStr('process'),
            'source': const VStr('repository'),
            'sha256': const VStr('ff'),
          },
        ),
      ),
      where: 'test',
    );

    expect(p.version, '0.1.0');
    expect(p.kind, PackageKind.process);
    expect(p.source, 'repository');
  });

  test('downstreamPeerOf: only brokers', () {
    final broker = Child(
      'plant',
      wire(
        NodeMeta(
          is_: const TText('wy:broker'),
          attr: {
            'root': const VStr('wy/plant'),
            'site': const VStr('plant'),
          },
        ),
      ),
    );
    final link = Child('modbus', wire(NodeMeta(is_: const TText('wy:link'))));

    final p = (downstreamPeerOf('edge', broker)! as Valid<Peer>).value;
    expect(p.site, 'plant');
    expect(p.kind, PeerKind.downstream);
    expect(p.parent, 'edge');
    expect(downstreamPeerOf('edge', link), isNull);
  });

  test('paramSpecsOf: install_repo of sys/links', () {
    final a = ActionMeta()
      ..params['name'] = ParamMeta(ty: TypeCode.string, required: true)
      ..params['package'] = ParamMeta(
        ty: TypeCode.string,
        required: true,
        enumValues: ['modbus', 'mqtt'],
      )
      ..params['zip'] = ParamMeta(ty: TypeCode.binary, editor: 'file')
      ..params['token'] = ParamMeta(
        ty: TypeCode.string,
        editor: 'password',
        placeholder: 'one-time',
      );

    final specs = paramSpecsOf(a);

    expect(
      [for (final s in specs) s.name],
      ['name', 'package', 'zip', 'token'],
    );
    expect(specs[0].required, isTrue);
    expect(specs[1].type, TypeCode.enum_);
    expect(specs[1].choices, ['modbus', 'mqtt']);
    expect(specs[2].editor, ParamEditor.file);
    expect(specs[3].secret, isTrue);
    expect(specs[3].editor, isNull);
    expect(specs[3].description, 'one-time');
  });

  test('agentTaskOf: a plan waiting for approval', () {
    final t = taskOf(
      taskRecord({
        'state': 'awaiting_approval',
        'ask': 'add a modbus device',
        'owner': 'user:admin',
        'plan': [
          {
            'n': 1,
            'invoke': 'wy/edge/downstream/modbus',
            'action': 'add_ip_connection',
            'args': {'host': '127.0.0.1', 'port': 502},
            'level': 'config',
            'approval': true,
            'reason': 'the device is new',
          },
        ],
        'log': ['read wy/edge/downstream'],
        'tokens': 1200,
      }),
      't1',
    );

    expect(t.state, TaskState.awaitingApproval);
    expect(t.plan.single.action, 'add_ip_connection');
    expect(t.plan.single.args['port'], 502);
    expect(t.plan.single.approval, isTrue);
    expect(t.log.single, 'read wy/edge/downstream');
    expect(t.tokens, 1200);
  });

  // A step of an agent link older than ADR 0049 (`{op, key, args}`) is no
  // step of the record Studio reads: such a link has no `doc` to read it
  // through (ADR 0049 §1), and a record that holds one names the field.
  test('agentTaskOf: a record that is not one names its field', () {
    expect(
      agentTaskOf(
        't1',
        taskRecord({
          'state': 'awaiting_approval',
          'plan': [
            {'op': 'invoke', 'key': 'wy/edge/downstream/modbus', 'n': 1},
          ],
        }),
      ),
      isA<Invalid<AgentTask>>().having(
        (i) => i.field,
        'field',
        'AgentTaskRecord.plan[0]',
      ),
    );
    expect(
      agentTaskOf('t1', Value.from({'state': 'done'})),
      isA<Invalid<AgentTask>>(),
      reason: 'the owner, the ask and the plan are required',
    );
    expect(
      agentTaskOf('t1', taskRecord({'state': 'thinking'})),
      isA<Invalid<AgentTask>>().having(
        (i) => i.field,
        'field',
        'AgentTaskRecord.state',
      ),
    );
  });

  group('values', () {
    test('time accepts seconds, milliseconds, microseconds and ISO text', () {
      final t = DateTime.utc(2026, 11, 8);
      final s = t.millisecondsSinceEpoch ~/ 1000;
      expect(time(VInt(s)), t);
      expect(time(VInt(s * 1000)), t);
      expect(time(VInt(s * 1000000)), t);
      expect(time(const VStr('2026-11-08T00:00:00Z')), t);
      expect(time(const VInt(0)), isNull);
    });

    test('toDart unwraps nested values', () {
      expect(
        toDart(
          Value.from({
            'a': [1, 2.5, true, null, 'x'],
          }),
        ),
        {
          'a': [1, 2.5, true, null, 'x'],
        },
      );
    });
  });

  group('valueText', () {
    // edge `sys/log_level`: enum ["error","warn","info","debug","trace"], v 2;
    // `downstream/modbus/line1/status` (wy:df-status), v 2 is Connected.
    const levels = ['error', 'warn', 'info', 'debug', 'trace'];
    const status = [
      'Unknown',
      'Connecting',
      'Connected',
      'Failed',
      'Stopped',
      'Stopped by Parent',
    ];

    test('an enum index is its name', () {
      expect(valueText(plainValueOf(2), choices: levels), 'info');
      expect(valueText(plainValueOf(2), choices: status), 'Connected');
      expect(valueText(plainValueOf(0), choices: status), 'Unknown');
      expect(valueText(plainValueOf(2.0), choices: levels), 'info');
    });

    test('an index out of range is the number', () {
      expect(valueText(plainValueOf(9), choices: levels), '9');
      expect(valueText(plainValueOf(-1), choices: levels), '-1');
    });

    test('a unit follows a number only, never an enum', () {
      expect(valueText(plainValueOf(2), choices: levels, unit: 'ms'), 'info');
      expect(valueText(plainValueOf(9), choices: levels, unit: 'ms'), '9');
      expect(valueText(plainValueOf(21.5), unit: '°C'), '21.5 °C');
      expect(valueText(plainValueOf(true), unit: '°C'), 'true');
      expect(valueText(plainValueOf('high'), unit: '°C'), 'high');
    });

    test('numbers are rounded for reading; structures are JSON', () {
      expect(valueText(plainValueOf(1.0 / 3)), '0.333');
      expect(valueText(plainValueOf(1234.56)), '1234.6');
      expect(valueText(plainValueOf(20.0)), '20');
      expect(valueText(plainValueOf(7)), '7');
      expect(valueText(plainValueOf(null)), 'null');
      expect(valueText(plainValueOf({'a': 1})), '{"a":1}');
      expect(valueText(plainValueOf([1, 2])), '[1,2]');
    });
  });
}
