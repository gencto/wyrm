import 'package:models/live_value.dart';
import 'package:models/plain_value.dart';
import 'package:models/port_side.dart';
import 'package:models/quality.dart' as m;
import 'package:wyrm_client/wyrm_client.dart';

import '../mappers/value_text.dart';
import '../mappers/values.dart';
import 'decoded.dart';
import 'live_fields.dart';
import 'live_value.dart';

/// The key of a live value of [node] in `flowEditor.ports` and
/// `flowEditor.previewPorts`: `<side>:<node>.<port>` (`in:avg.in`,
/// `out:avg.out`, `param:avg.size_s`).
String portKey(PortSide side, String node, String port) =>
    '${side.prefix}:$node.$port';

/// The side and the port of [key] ([portKey]) of [node]; null when it is
/// no key of that node.
(PortSide, String)? sideOfKey(String key, String node) {
  for (final side in PortSide.values) {
    final prefix = portKey(side, node, '');
    if (key.startsWith(prefix)) {
      return (side, key.substring(prefix.length));
    }
  }
  return null;
}

/// One row of `dataflows/<id>` ▸ `watch` or `dataflows` ▸ `preview` (ADR
/// 0038 §3, spec 06): a snapshot or the changes since the row before, a
/// heartbeat, or the last row of a stream ended by a redeploy.
final class FlowRow {
  const FlowRow({
    required this.t,
    this.snapshot = false,
    this.redeployed = false,
    this.version,
    this.ports = const {},
    this.sinks = const {},
    this.gone = const [],
  });

  /// When the engine made it.
  final DateTime t;

  /// Every value of the flow, not only the changed ones: the values held
  /// before go.
  final bool snapshot;

  /// The flow was deployed again ([version]): the values belong to
  /// another version.
  final bool redeployed;
  final int? version;

  /// Each node's `in` and `out` samples and its `params`, by [portKey].
  final Map<String, LiveValue> ports;

  /// What a sink of a preview WOULD write, by node (`sinks`).
  final Map<String, LiveValue> sinks;

  /// The nodes of a `repeat`'s instances that stopped since the row before
  /// (`gone`, spec 06 0.2.44): their values go.
  final List<String> gone;
}

const _shape = 'flow row';

/// A row of `watch` or `preview`; [now] stands for a row with no `t`.
/// [Invalid] when the row is no map, or `nodes`/`sinks` are not a map and
/// an array. A node whose ports are of another shape is left out with a
/// warning.
Decoded<FlowRow> flowRowOf(Value r, {required DateTime now}) {
  if (r is! VMap) {
    return const Invalid(_shape, '', 'not a map');
  }
  if (r['redeployed'] case final v? when v is! VNull) {
    return Valid(FlowRow(t: now, redeployed: true, version: integer(v)));
  }
  final t = time(r['t']) ?? now;
  final ports = <String, LiveValue>{};
  switch (r['nodes']) {
    case null || VNull():
      break;
    case VMap(:final v):
      for (final MapEntry(key: node, value: p) in v.entries) {
        if (p is! VMap) {
          decodeLog.warning('$_shape: nodes.$node: not a map');
          continue;
        }
        for (final side in const [PortSide.input, PortSide.output]) {
          if (p[side.prefix] case VMap(:final v)) {
            for (final MapEntry(key: port, value: s) in v.entries) {
              ports[portKey(side, node, port)] = flowSample(s, t);
            }
          }
        }
        if (p['params'] case VMap(:final v)) {
          for (final MapEntry(key: name, value: x) in v.entries) {
            ports[portKey(PortSide.param, node, name)] = LiveValue(
              time: t,
              value: plainOfWire(x),
            );
          }
        }
      }
    default:
      return const Invalid(_shape, 'nodes', 'not a map');
  }
  final sinks = <String, LiveValue>{};
  switch (r['sinks']) {
    case null || VNull():
      break;
    case VArray(:final v):
      for (final (i, s) in v.indexed) {
        switch (s['node']) {
          case VStr(:final v):
            sinks[v] = LiveValue(time: t, value: plainOfWire(s['value']));
          default:
            decodeLog.warning('$_shape: sinks[$i].node: missing');
        }
      }
    default:
      return const Invalid(_shape, 'sinks', 'not an array');
  }
  final gone = <String>[];
  switch (r['gone']) {
    case null || VNull():
      break;
    case VArray(:final v):
      for (final (i, n) in v.indexed) {
        switch (n) {
          case VStr(:final v):
            gone.add(v);
          default:
            decodeLog.warning('$_shape: gone[$i]: not a text');
        }
      }
    default:
      return const Invalid(_shape, 'gone', 'not an array');
  }
  return Valid(
    FlowRow(
      t: t,
      snapshot: boolean(r['snapshot']) ?? false,
      ports: ports,
      sinks: sinks,
      gone: gone,
    ),
  );
}

/// A sample `[v, q]` of a row, q a quality code or name; a bare value is
/// good.
LiveValue flowSample(Value s, DateTime t) {
  final (v, q) = switch (s) {
    VArray(:final v) when v.length >= 2 => (v[0], v[1]),
    VArray(:final v) when v.length == 1 => (v[0], null),
    _ => (s, null),
  };
  return LiveValue(
    time: t,
    value: plainOfWire(v),
    quality: switch (Quality.fromValue(q)) {
      Quality.uncertain => m.Quality.uncertain,
      Quality.bad => m.Quality.bad,
      _ => m.Quality.good,
    },
  );
}

/// The arguments of `watch {max_hz, nodes?}`: [nodes] names the nodes
/// shown (spec 06 0.2.44: `r/3` an instance of a repeat); empty, all of
/// them.
Value watchArgs(int maxHz, {Iterable<String> nodes = const []}) => VMap({
  'max_hz': VInt(maxHz),
  if (nodes.isNotEmpty) 'nodes': VArray([for (final n in nodes) VStr(n)]),
});

/// Whether [key] ([portKey]) is a key of a node under [prefix] (`r/3/`:
/// every node of instance 3 of the repeat `r`).
bool isKeyUnder(String key, String prefix) =>
    PortSide.values.any((side) => key.startsWith('${side.prefix}:$prefix'));

/// Whether [key] ([portKey]) is a key of one of [nodes].
bool isKeyOfAny(String key, Set<String> nodes) =>
    nodes.any((n) => sideOfKey(key, n) != null);

/// What an event output (`sent`, `ok`, `error`, ADR 0040 §2) last sent:
/// `{event, id, code?, message?}`.
final class FlowEvent {
  const FlowEvent({this.code, this.message});

  /// An error's code (`busy`, a status name or number), as its text.
  final String? code;

  /// An error's message; null when it sent none.
  final String? message;
}

/// The event a live value of an event output holds; null when it holds
/// none (no map, or neither `event` nor `code`).
FlowEvent? flowEventOf(PlainValue? value) {
  final m = liveFields(value);
  bool given(String f) => m?[f] != null && m?[f] is! PlainValueNothing;
  if (m == null || !(given('event') || given('code'))) {
    return null;
  }
  return FlowEvent(
    code: switch (m['code']) {
      null || PlainValueNothing() => null,
      final c => plainText(c),
    },
    message: switch (m['message']) {
      PlainValueText(:final text) when text.isNotEmpty => text,
      _ => null,
    },
  );
}
