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
/// Any answer is one: the rows that are no records are its lines. A JSON
/// document answered as text ([_documentOf]) is shown as what it says.
ActionAnswer actionAnswerOf(List<Value> rows) {
  if (_documentOf(rows) case _Document(:final text, :final json)) {
    final lines = prettyJson(json).split('\n');
    return ActionAnswer(
      count: 1,
      lines: lines.lock,
      rowLines: [lines.length].lock,
      document: text,
    );
  }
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

/// A JSON object answered as text, and what it says.
final class _Document {
  const _Document(this.text, this.json);

  final String text;
  final Map<String, Object?> json;
}

/// The document [rows] are: one row that is a JSON object as text (the
/// storage's `export`), or a map of that text alone under `json` (the
/// `export` of a driver's node). Null for every other answer.
_Document? _documentOf(List<Value> rows) {
  final text = switch (rows) {
    [VStr(:final v)] => v,
    [VMap(v: {'json': VStr(:final v)} && final m)] when m.length == 1 => v,
    _ => null,
  };
  if (text == null || !text.trimLeft().startsWith('{')) {
    return null;
  }
  try {
    return switch (jsonDecode(text)) {
      final Map<String, Object?> json => _Document(text, json),
      _ => null,
    };
  } on FormatException {
    return null;
  }
}

/// The text of the file `Save as…` writes of [a]: the document it is, to
/// the letter, so that the `import` beside that `export` takes the file as
/// it is; else its rows ([answerJson]).
String answerFileText(ActionAnswer a) => a.document ?? '${answerJson(a)}\n';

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

/// A field as text; bytes as the JSON line has them.
String _cell(Value? v) => switch (v) {
  null || VNull() => '',
  VBytes(:final v) => jsonEncode(jsonOfBytes(v)),
  _ => '${toDart(v)}',
};
