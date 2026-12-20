import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/flow_progress.dart';
import 'package:models/flow_run_state.dart';
import 'package:models/flow_step_state.dart';
import 'package:models/plain_value.dart';
import 'package:models/repeat_progress.dart';
import 'package:models/repeat_row.dart';
import 'package:models/step_progress.dart';

import 'decoded.dart';
import 'fields.dart';
import 'live_fields.dart';

/// The shape [flowProgressOf] reads, as an [Invalid] names it.
const _shape = 'flow progress';

/// The value of `dataflows/<id>/progress/<pipeline>` (spec 06 0.2.42 to
/// 0.2.44), as a live sample hands it:
///
/// ```
/// {pipeline, run, state, start?, end?,
///  steps: {<name>: {state, message?, start?, end?, count?, total?}},
///  repeated?: {<repeat>/<id>: {state, instances, done, failed, running,
///                              rows: [{row, step, label?}]}}}
/// ```
///
/// Times are µs since the epoch. A value that is no map, a field missing
/// or of another type, and a state name the spec does not have are
/// [Invalid] with the field (`steps.backup.state`); fields the spec does
/// not name are passed over (an older reader of a newer map). The rows of
/// a repeated step are put in row order, whatever order they came in.
Decoded<FlowProgress> flowProgressOf(PlainValue? value) {
  final f = liveFields(value);
  if (f == null) {
    return const Invalid(_shape, '', 'not a map');
  }
  return decoding(
    _shape,
    () => FlowProgress(
      pipeline: _text(f, 'pipeline', ''),
      run: _whole(f, 'run', ''),
      state: _name(f, 'state', '', FlowRunState.fromWire),
      start: _time(f, 'start', ''),
      end: _time(f, 'end', ''),
      steps: _map(f['steps'], 'steps', _step),
      repeated: switch (f['repeated']) {
        null || PlainValueNothing() => const IMapConst({}),
        final r => _map(r, 'repeated', _repeat),
      },
    ),
  );
}

StepProgress _step(PlainValue v, String at) {
  final f = _fields(v, at);
  return StepProgress(
    state: _name(f, 'state', at, FlowStepState.fromWire),
    message: _textOr(f, 'message', at),
    start: _time(f, 'start', at),
    end: _time(f, 'end', at),
    count: _wholeOr(f, 'count', at),
    total: _wholeOr(f, 'total', at),
  );
}

RepeatProgress _repeat(PlainValue v, String at) {
  final f = _fields(v, at);
  return RepeatProgress(
    state: _name(f, 'state', at, FlowStepState.fromWire),
    instances: _whole(f, 'instances', at),
    done: _whole(f, 'done', at),
    failed: _whole(f, 'failed', at),
    running: _whole(f, 'running', at),
    rows: _rows(f['rows'], '$at.rows'),
  );
}

/// The instances of a repeated step at [at], sorted by row.
IList<RepeatRow> _rows(PlainValue? v, String at) {
  final items = switch (v) {
    null || PlainValueNothing() => throw BadField(at, 'missing'),
    PlainValueList(:final items) => items,
    _ => throw BadField(at, 'not a list'),
  };
  final rows = [
    for (final (i, item) in items.indexed) _row(item, '$at[$i]'),
  ]..sort((a, b) => a.row.compareTo(b.row));
  return rows.lock;
}

RepeatRow _row(PlainValue v, String at) {
  final f = _fields(v, at);
  return RepeatRow(
    row: _whole(f, 'row', at),
    step: _text(f, 'step', at),
    label: _textOr(f, 'label', at),
  );
}

/// The entries of the map [v] at [at], each read by [read] at
/// `<at>.<key>`.
IMap<String, T> _map<T>(
  PlainValue? v,
  String at,
  T Function(PlainValue v, String at) read,
) {
  final f = _fields(v, at);
  return {for (final e in f.entries) e.key: read(e.value, '$at.${e.key}')}.lock;
}

Map<String, PlainValue> _fields(PlainValue? v, String at) => switch (v) {
  null || PlainValueNothing() => throw BadField(at, 'missing'),
  _ => liveFields(v) ?? (throw BadField(at, 'not a map')),
};

String _field(String at, String field) => at.isEmpty ? field : '$at.$field';

String _text(Map<String, PlainValue> f, String field, String at) =>
    _textOr(f, field, at) ?? (throw BadField(_field(at, field), 'missing'));

String? _textOr(Map<String, PlainValue> f, String field, String at) =>
    switch (liveText(f[field], _shape, field)) {
      Valid(:final value) => value,
      Invalid() => throw BadField(_field(at, field), 'not a text'),
    };

int _whole(Map<String, PlainValue> f, String field, String at) =>
    _wholeOr(f, field, at) ?? (throw BadField(_field(at, field), 'missing'));

int? _wholeOr(Map<String, PlainValue> f, String field, String at) =>
    switch (liveInt(f[field], _shape, field)) {
      Valid(:final value) => value,
      Invalid() => throw BadField(_field(at, field), 'not a whole number'),
    };

/// A time in µs since the epoch, or null when absent.
DateTime? _time(Map<String, PlainValue> f, String field, String at) =>
    switch (_wholeOr(f, field, at)) {
      final us? => DateTime.fromMicrosecondsSinceEpoch(us, isUtc: true),
      null => null,
    };

E _name<E>(
  Map<String, PlainValue> f,
  String field,
  String at,
  E? Function(String wire) fromWire,
) => switch (liveName(f[field], fromWire, _shape, field)) {
  Valid(value: final e?) => e,
  Valid() => throw BadField(_field(at, field), 'missing'),
  Invalid(:final reason) => throw BadField(_field(at, field), reason),
};
