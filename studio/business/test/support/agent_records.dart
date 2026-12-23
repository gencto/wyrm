import 'package:business/wyrm/decode/agent_task.dart';
import 'package:business/wyrm/decode/decoded.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:models/agent_task.dart';
import 'package:wyrm_client/wyrm_client.dart';

/// The record (`~state`) of a task as the agent link writes it: [fields],
/// and the fields the link always writes (`links/agent/src/lib.rs`: owner,
/// ask, plan, plan_hash, step, log, tokens) where a test leaves them out.
/// `plan_hash` is the link's hash of the plan, as the link makes it.
Value taskRecord(Map<String, Object?> fields) {
  final plan = Value.from(fields['plan'] ?? const <Object?>[]);
  return Value.from({
    'owner': '',
    'ask': '',
    'plan': const <Object?>[],
    'plan_hash': planHash(plan),
    'step': 0,
    'log': const <Object?>[],
    'tokens': 0,
    ...fields,
  });
}

/// The task [record] decodes to; a record that does not decode fails the
/// test with its field.
AgentTask taskOf(Value record, [String id = 't']) =>
    switch (agentTaskOf(id, record)) {
      Valid(:final value) => value,
      Invalid(:final field, :final reason) => fail('$field: $reason'),
    };

/// A record of a task whose plan deploys the flow `co2`: it reads a
/// subtree and writes one point. [base] is the deployed version it was
/// written on, null for a new flow; [reads] `false`: a definition Studio
/// cannot draw.
Map<String, Object?> deployRecord({int? base = 3, bool reads = true}) => {
  'state': 'awaiting_approval',
  'owner': 'user:olena',
  'ask': 'open the damper on high CO2',
  'plan': [
    {
      'n': 1,
      'deploy': 'wy/central/dataflows',
      'def': {
        'id': 'co2',
        'version': (base ?? 0) + 1,
        'nodes': {
          'all': {'type': 'subscribe', 'key': 'downstream/ahu/**'},
          'damper': reads
              ? {'type': 'set', 'path': 'downstream/ahu/damper'}
              : <String, Object?>{},
        },
        'edges': [
          ['all.out', 'damper.in'],
        ],
      },
      'proposal': {
        'kind': 'flow',
        'id': 'co2',
        'change': base == null ? 'new' : 'changed',
        if (base != null) 'base': {'version': base, 'sha256': 'ab'},
        'blocks': 2,
        'targets': [
          {'key': 'wy/central/downstream/ahu/damper/~set', 'level': 'write'},
        ],
        'sources': ['wy/central/downstream/ahu/**'],
      },
      'level': 'config',
      'approval': true,
      'check': 'now',
    },
  ],
  'tokens': 12,
};
