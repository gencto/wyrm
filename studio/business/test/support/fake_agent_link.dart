import 'dart:convert';
import 'dart:typed_data';

import 'package:wyrm_client/wyrm_client.dart';

import 'agent_records.dart';
import 'fake_wyrm.dart';

/// The agent link's side of the calls for Studio (`contracts/studio/`,
/// ADR 0058, amendment 2, §3) on a [FakeWyrmApi], as strict as the link:
/// an answer is taken once, for the call that waits, from the instance
/// that asked. The model is the test: it raises the calls.
final class FakeAgentLink {
  FakeAgentLink(this.api, {this.owner = 'user:admin', this.takes = _all}) {
    api
      ..children_['wy/central/sys/links'] = [Child('agent', NodeMeta())]
      ..metas['wy/central/sys/links/agent'] = NodeMeta(
        attr: {'driver': const VStr('agent'), 'mode': const VStr('embedded')},
      )
      ..metas[agent] = NodeMeta(
        cfg: {'model': const VStr('claude-opus-5-5')},
        actions: {
          'ask': ActionMeta(
            params: {
              for (final p in ['task', 'parent', 'context', ...takes])
                p: ParamMeta(),
            },
          ),
        },
      )
      ..children_['$agent/tasks'] = []
      ..answers['$agent ▸ ask'] = _ask;
  }

  static const agent = 'wy/central/downstream/agent';
  static const _all = ['studio', 'draft'];

  final FakeWyrmApi api;
  final String owner;

  /// What its `ask` takes beyond the task; none: a link of before.
  final List<String> takes;

  /// The `studio` and the `draft` of each ask, in order.
  final asks = <Map<String, Value>>[];

  /// The answers it took, by the number of the call: `result` or `error`.
  final taken = <int, Map<String, Object?>>{};

  /// The answers it refused.
  var refused = 0;

  final _calls = <Map<String, Object?>>[];
  final _bodies = <int, List<int>>{};
  String? _instance;
  var _tasks = 0;
  String? _task;

  String get _key => '$agent/tasks/$_task';

  /// Runs before the ask is answered: what comes in on another stream.
  void Function(String task)? early;

  List<Value> _ask(Value? args) {
    final fields = (args! as VMap).v;
    asks.add(fields);
    final task = _task = 't-${++_tasks}';
    _calls.clear();
    _instance = switch (fields['studio']) {
      VMap(:final v) => (v['instance']! as VStr).v,
      _ => null,
    };
    _record(
      parent: switch (fields['parent']) {
        VStr(:final v) => v,
        _ => null,
      },
    );
    api
      ..answers['$_key ▸ studio_args'] = _args
      ..answers['$_key ▸ studio_result'] = _result;
    early?.call(task);
    return [
      Value.from({'task': task, 'state': 'planning'}),
    ];
  }

  void _record({String? parent}) {
    api.docs['$_key ~state'] = taskRecord({
      'state': 'planning',
      'owner': owner,
      'ask': 'make a page',
      'parent': ?parent,
      'studio_calls': _calls,
    });
  }

  /// The model calls [op] with [args], or `draft` with the text [body];
  /// the number of the call. Nobody is told before [raise].
  int call(String op, {Map<String, Object?>? args, String? body}) {
    final id = _calls.length + 1;
    _calls.add({
      'id': id,
      'op': op,
      'args': ?args,
      if (body != null) 'bytes': utf8.encode(body).length,
      'done': false,
    });
    if (body != null) {
      _bodies[id] = utf8.encode(body);
    }
    _record();
    return id;
  }

  /// Says in the task's value that the call [id] waits.
  void raise(int id) => value({'studio': id});

  void value(Map<String, Object?> more, {String? task}) =>
      api.subs['$agent/tasks/*']!.add(
        ValSample(
          task == null ? _key : '$agent/tasks/$task',
          Sample(
            Value.from({'state': 'planning', 'step': 0, 'of': 0, ...more}),
            t: 0,
          ),
        ),
      );

  /// The text comes in parts of 48 KiB, cut wherever they end: also inside
  /// a character.
  List<Value> _args(Value? args) {
    final fields = (args! as VMap).v;
    _check(fields);
    final body = _bodies[(fields['id']! as VInt).v]!;
    return [
      for (var i = 0; i < body.length; i += 49152)
        VBytes(
          Uint8List.fromList(
            body.sublist(i, (i + 49152).clamp(0, body.length)),
          ),
        ),
    ];
  }

  void _check(Map<String, Value> fields) {
    final id = (fields['id']! as VInt).v;
    if (fields['instance'] != VStr(_instance!)) {
      refused++;
      throw WyrmException.of(Status.permissionDenied, 'another instance');
    }
    if (_calls[id - 1]['done'] == true) {
      refused++;
      throw WyrmException.of(Status.invalidParameter, 'it waits no more');
    }
  }

  List<Value> _result(Value? args) {
    final fields = (args! as VMap).v;
    _check(fields);
    final answer = {...fields}
      ..removeWhere((k, _) => k == 'id' || k == 'instance');
    if (answer.length != 1 || VMap(answer).toCbor().length > 65536 + 16) {
      refused++;
      throw WyrmException.of(Status.invalidParameter, 'not an answer');
    }
    final id = (fields['id']! as VInt).v;
    taken[id] = {
      for (final MapEntry(:key, :value) in answer.entries) key: plain(value),
    };
    _calls[id - 1]['done'] = true;
    _record();
    return const [];
  }

  static Object? plain(Value v) => switch (v) {
    VMap(:final v) => {
      for (final MapEntry(:key, :value) in v.entries) key: plain(value),
    },
    VArray(:final v) => [for (final x in v) plain(x)],
    VStr(:final v) => v,
    VInt(:final v) => v,
    VBool(:final v) => v,
    _ => null,
  };
}
