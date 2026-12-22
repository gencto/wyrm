import 'dart:convert';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/action_answer.dart';
import 'package:wyrm_client/wyrm_client.dart';

import '../mappers/values.dart';
import 'pretty_json.dart';

/// The rows a node's action answered (`invoke`, one per result) as the
/// Explorer shows them: a table when they are records (a row that is a map,
/// or an array of maps), else each row as indented JSON.
///
/// Any answer is one: the rows that are no records are its lines.
ActionAnswer actionAnswerOf(List<Value> rows) {
  final records = <Map<String, Value>>[
    for (final r in rows)
      ...switch (r) {
        VArray(:final v) => [
          for (final e in v)
            if (e case VMap(:final v)) v,
        ],
        VMap(:final v) => [v],
        _ => const <Map<String, Value>>[],
      },
  ];
  final lines = [
    for (final r in rows) prettyJson(toDart(r)).split('\n'),
  ];
  final columns = {for (final r in records) ...r.keys}.take(6).toList();
  final table = records.length == lines.length || records.length > 1;
  return ActionAnswer(
    columns: columns.lock,
    rows: table
        ? [
            for (final r in records.take(200))
              [for (final c in columns) _cell(r[c])].lock,
          ].lock
        : const IListConst([]),
    count: records.isEmpty ? lines.length : records.length,
    lines: [for (final l in lines) ...l].lock,
    rowLines: [for (final l in lines) l.length].lock,
  );
}

/// The [rows] an action answered say something worth showing: any row
/// that is not null and not a bare acknowledgement (a map of `success`
/// alone). `{success: true, message}` says its message; no row, a null or
/// `{success: true}` only says that the action ran.
bool answerSays(List<Value> rows) => rows.any(
  (r) => switch (r) {
    VNull() => false,
    VMap(:final v) => v.keys.any((k) => k != 'success'),
    _ => true,
  },
);

/// The answer [a] as the text of a JSON file: the rows as they came, with
/// nothing cut (a table on screen shows its first 200 records and six
/// fields; the file has all). One row is that value; several, or none, are
/// an array of them. Indented as [prettyJson] writes it: the text of the
/// lines on screen, so the file says what the screen says.
String answerJson(ActionAnswer a) {
  if (a.rowLines.length == 1) {
    return a.lines.join('\n');
  }
  if (a.rowLines.isEmpty) {
    return '[]';
  }
  final out = StringBuffer('[\n');
  var at = 0;
  for (final (i, n) in a.rowLines.indexed) {
    for (var l = 0; l < n; l++) {
      out
        ..write('  ')
        ..write(a.lines[at + l])
        ..write(l + 1 < n ? '\n' : '');
    }
    at += n;
    out.write(i + 1 < a.rowLines.length ? ',\n' : '\n');
  }
  out.write(']');
  return out.toString();
}

/// A field as its JSON line reads it back: bytes in base64.
String _cell(Value? v) => switch (v) {
  null || VNull() => '',
  VBytes(:final v) => base64Encode(v),
  _ => '${toDart(v)}',
};
