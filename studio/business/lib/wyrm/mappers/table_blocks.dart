import 'dart:convert';

import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/field_hint.dart';
import 'package:models/hint_editor.dart';
import 'package:models/item_spec.dart';
import 'package:models/json_value.dart';
import 'package:models/param_spec.dart';
import 'package:models/plain_value.dart';

import '../decode/table_value.dart';
import '../labels.dart';
import 'flow_canvas.dart';

// The table blocks of spec 06 0.2.46 (ADR 0077) as the editor reads them:
// the conditions of a filter and of the table editors, the columns of a
// live table and their kinds, the rows of a map of cells. Which block has
// which of them is the catalog's word (`items`, `keys`, `editor`); nothing
// here names a block type.

// ---------- the wire names of a condition ----------

/// The keys of an item of `conditions`: a condition `{column, op, value}`
/// or a group `{match, conditions}` (docs/flow-blocks.md, "Filter with
/// conditions").
const condColumnKey = 'column';
const condOpKey = 'op';
const condValueKey = 'value';
const condMatchKey = 'match';
const condListKey = 'conditions';

/// The operator whose value is a list (`a,b,c`, or a JSON list) and the one
/// whose value is a pair (`[low, high]`).
const listOperator = 'in';
const pairOperator = 'between';

/// How the conditions of a list join when nothing says it.
const matchAll = 'all';

/// The engine's bounds (ADR 0077 §3, docs/flow-blocks.md): a flow with more
/// is refused at deploy, so the editor refuses it first. The catalog does
/// not carry them.
const maxConditions = 32;
const maxInItems = 256;

/// The outputs of a filter that count its rows.
const countPort = 'count';
const totalPort = 'total';

// ---------- conditions ----------

/// One condition, with its number [index]: conditions count from 0 through
/// the whole list, a group's conditions in place, and `value.<index>` is
/// its port.
final class Cond {
  const Cond({
    required this.index,
    required this.column,
    required this.op,
    required this.value,
  });

  final int index;
  final String column;
  final String op;
  final JsonValue value;
}

/// An item of a list of conditions.
sealed class CondItem {
  const CondItem();
}

final class CondOne extends CondItem {
  const CondOne(this.cond);

  final Cond cond;
}

/// A group: conditions only (one level), joined by [match].
final class CondGroup extends CondItem {
  const CondGroup(this.match, this.conditions);

  final String match;
  final List<Cond> conditions;
}

/// How a group joins: its `match`, else [matchAll].
String _matchOf(JsonValue? v) {
  final m = _text(v);
  return m.isEmpty ? matchAll : m;
}

String _text(JsonValue? v) => switch (v) {
  JsonText(:final text) => text,
  null || JsonNull() => '',
  final other => jsonEncode(other.raw),
};

/// The items of the list of conditions [v], numbered as the engine numbers
/// them. A value that is no list gives none; an item that is no map is
/// left out.
List<CondItem> condItemsOf(JsonValue? v) {
  var n = 0;
  Cond cond(IMap<String, JsonValue> f) => Cond(
    index: n++,
    column: _text(f[condColumnKey]),
    op: _text(f[condOpKey]),
    value: f[condValueKey] ?? const JsonNull(),
  );
  return [
    if (v case JsonList(:final items))
      for (final item in items)
        if (item case JsonMap(:final fields))
          if (fields[condListKey] case JsonList(items: final inner))
            CondGroup(
              _matchOf(fields[condMatchKey]),
              [
                for (final x in inner)
                  if (x case JsonMap(fields: final g)) cond(g),
              ],
            )
          else
            CondOne(cond(fields)),
  ];
}

/// Every condition of [v] in the order of its number.
List<Cond> flatConditionsOf(JsonValue? v) => [
  for (final item in condItemsOf(v))
    ...switch (item) {
      CondOne(:final cond) => [cond],
      CondGroup(:final conditions) => conditions,
    },
];

/// What a condition's value reads in its field: a text as it is, a pair as
/// `1, 5`, a list as `a, b, c`, else JSON.
String condValueText(JsonValue v) => switch (v) {
  JsonNull() => '',
  JsonText(:final text) => text,
  JsonList(:final items)
      when items.every((x) => x is JsonText || x is JsonNumber) =>
    [for (final x in items) _text(x)].join(', '),
  final other => jsonEncode(other.raw),
};

/// How many items the list operator reads in [text] (`a,b,c`, or a JSON
/// list).
int inItemCount(String text) {
  final s = text.trim();
  if (s.isEmpty) {
    return 0;
  }
  if (s.startsWith('[')) {
    if (typedText(s, FieldEdit.json) case JsonList(:final items)) {
      return items.length;
    }
  }
  return s.split(',').length;
}

/// The kinds of value the operators of a condition are grouped by, as the
/// catalog names them (`groups`).
const groupNumber = 'number';
const groupText = 'text';
const groupBool = 'bool';
const groupTime = 'time';
const groupAny = 'any';

/// The value typed for operator [op] as the engine reads it: nothing for an
/// operator that takes none, a pair for [pairOperator], a text for a text
/// operator (`equals` `5` compares with the text), else JSON when it reads
/// as JSON (`5`, `true`), else the text.
JsonValue condValueOf(String op, String text, ItemSpec? ops) {
  if (ops?.noValue.contains(op) ?? false) {
    return const JsonNull();
  }
  if (text.trim().isEmpty) {
    return const JsonNull();
  }
  if (op == pairOperator && !text.trim().startsWith('[')) {
    final parts = text.split(',');
    if (parts.length == 2) {
      return JsonList.items(
        [for (final p in parts) typedText(p.trim(), FieldEdit.any)].lock,
      );
    }
  }
  if (op == listOperator && !text.trim().startsWith('[')) {
    return JsonText(text);
  }
  final textual = ops?.groups[groupText]?.contains(op) ?? false;
  return textual && op != listOperator
      ? JsonText(text)
      : typedText(text, FieldEdit.any);
}

/// The list of conditions the builder hands on ([rows]: the same shape,
/// every value a text) as the engine reads it: each value typed by its
/// operator ([condValueOf], with [items] of the catalog), an empty `match`
/// left out. Anything that is no list is [rows] as it is.
JsonValue conditionsOfRows(JsonValue rows, IList<ItemSpec> items) {
  if (rows is! JsonList) {
    return rows;
  }
  final ops = items.where((i) => i.key == condOpKey).firstOrNull;
  JsonValue cond(IMap<String, JsonValue> f) {
    final op = _text(f[condOpKey]);
    final value = condValueOf(op, _text(f[condValueKey]), ops);
    return JsonMap.fields(
      {
        condColumnKey: JsonText(_text(f[condColumnKey]).trim()),
        condOpKey: JsonText(op),
        if (value is! JsonNull) condValueKey: value,
      }.lock,
    );
  }

  return JsonList.items(
    [
      for (final item in rows.items)
        if (item case JsonMap(:final fields))
          if (fields[condListKey] case JsonList(items: final inner))
            JsonMap.fields(
              {
                condMatchKey: JsonText(_matchOf(fields[condMatchKey])),
                condListKey: JsonList.items(
                  [
                    for (final x in inner)
                      if (x case JsonMap(fields: final g)) cond(g),
                  ].lock,
                ),
              }.lock,
            )
          else
            cond(fields),
    ].lock,
  );
}

/// Why a list of conditions is refused before it is written.
enum CondRefusal {
  /// More than [maxConditions].
  tooMany,

  /// A list operator with more than [maxInItems] items.
  tooManyItems,
}

/// Why the engine would refuse the conditions [v] at deploy for their size;
/// null when it would not.
CondRefusal? condRefusalOf(JsonValue? v) {
  final all = flatConditionsOf(v);
  if (all.length > maxConditions) {
    return CondRefusal.tooMany;
  }
  for (final c in all) {
    final n = switch (c.value) {
      JsonList(:final items) => items.length,
      JsonText(:final text) => inItemCount(text),
      _ => 0,
    };
    if (c.op == listOperator && n > maxInItems) {
      return CondRefusal.tooManyItems;
    }
  }
  return null;
}

/// The comparisons of a condition, which a menu reads as their signs.
enum CompareSign {
  eq('eq', '='),
  ne('ne', '≠'),
  lt('lt', '<'),
  le('le', '≤'),
  gt('gt', '>'),
  ge('ge', '≥');

  const CompareSign(this.wire, this.sign);

  /// The operator's name in the config.
  final String wire;
  final String sign;

  static CompareSign? fromWire(String s) =>
      values.where((c) => c.wire == s).firstOrNull;
}

/// What an operator reads in a menu: the signs of the comparisons, else its
/// name in words (`starts_with` → `starts with`).
String operatorLabel(String op) =>
    CompareSign.fromWire(op)?.sign ?? humanize(op).toLowerCase();

// ---------- the columns of a live table ----------

/// What a column of a live table holds, as far as its cells say.
enum ColumnKind { number, text, boolean, unknown }

/// How many rows [columnKindsOf] reads: enough to tell a column's kind,
/// bounded for a table of 10 000 rows.
const _kindRows = 64;

/// The kind of each column of [t], by its first cells that hold a value. A
/// column of both numbers and texts is a text.
Map<String, ColumnKind> columnKindsOf(TableValue t) {
  final out = <String, ColumnKind>{};
  for (final (i, name) in t.columns.indexed) {
    var kind = ColumnKind.unknown;
    for (final row in t.rows.take(_kindRows)) {
      final cell = switch (i < row.length ? row[i] : null) {
        PlainValueNumber() => ColumnKind.number,
        PlainValueText(:final text) when text.isNotEmpty => ColumnKind.text,
        PlainValueFlag() => ColumnKind.boolean,
        _ => null,
      };
      if (cell == null) {
        continue;
      }
      if (kind == ColumnKind.unknown) {
        kind = cell;
      } else if (kind != cell) {
        kind = ColumnKind.text;
        break;
      }
    }
    out[name] = kind;
  }
  return out;
}

/// The operators of [ops] (the catalog's `op` item) that suit a column of
/// [kind]: its own group, a time (µs or a date text) for a number or a
/// text, and the ones any cell takes. A column of no known kind, or a
/// catalog without groups, takes every operator.
List<String> operatorsFor(ItemSpec ops, ColumnKind kind) {
  List<String> of(String group) => ops.groups[group]?.unlock ?? const [];
  final own = switch (kind) {
    ColumnKind.number => [...of(groupNumber), ...of(groupTime)],
    ColumnKind.text => [...of(groupText), ...of(groupTime)],
    ColumnKind.boolean => of(groupBool),
    ColumnKind.unknown => const <String>[],
  };
  if (own.isEmpty) {
    return ops.choices.unlock;
  }
  final suited = {...own, ...of(groupAny)};
  return [
    for (final c in ops.choices)
      if (suited.contains(c)) c,
  ];
}

// ---------- hints ----------

/// The hint of [p] when it asks for one column or several.
FieldHint? columnHintOf(ParamSpec p) => switch (p.hint) {
  final h?
      when h.editor == HintEditor.column || h.editor == HintEditor.columns =>
    h,
  _ => null,
};

/// Whether [p] is a list of conditions: a list whose items have operators
/// grouped by the kind of value (`items[].groups`).
bool isConditions(ParamSpec p) => p.items.any((i) => i.groups.isNotEmpty);

/// Whether [p] is a list of maps the catalog describes key by key
/// (`rename` `[{from, to}]`), which is no list of conditions.
bool isItemRows(ParamSpec p) => p.items.isNotEmpty && !isConditions(p);

/// Whether [p] is a map whose keys are columns (`cells`, `row`): typed as
/// rows of a column and its value.
bool isCellMap(ParamSpec p) => p.keysHint?.editor == HintEditor.column;

/// The row keys of a map of cells.
const cellColumnKey = 'column';
const cellValueKey = 'value';

/// The map of cells [v] as its rows, in its order.
List<Map<String, String>> cellRowsOf(JsonValue v) => [
  if (v case JsonMap(:final fields))
    for (final MapEntry(:key, :value) in fields.entries)
      {cellColumnKey: key, cellValueKey: _text(value)},
];

/// The rows [rows] of a map of cells (a list of maps, as the rows editor
/// hands them) as the map the engine reads: a row without a column is left
/// out; a value is read as JSON when it is JSON (`7`, `true`), else as a
/// text. Anything else is [rows] as it is.
JsonValue cellsOfRows(JsonValue rows) {
  if (rows is! JsonList) {
    return rows;
  }
  final out = <String, JsonValue>{};
  for (final item in rows.items) {
    if (item case JsonMap(:final fields)) {
      final column = _text(fields[cellColumnKey]).trim();
      if (column.isEmpty) {
        continue;
      }
      final cell = _text(fields[cellValueKey]);
      out[column] = cell.trim().isEmpty
          ? const JsonNull()
          : typedText(cell, FieldEdit.any);
    }
  }
  return JsonMap.fields(out.lock);
}

/// Several columns as their parameter holds them: the list of names the
/// engine reads (`name_list`: a list of texts, or one text with commas
/// between), so a name with a comma or a space stays one name. None is
/// nothing: the parameter leaves the config.
JsonValue columnsValueOf(Iterable<String> names) => names.isEmpty
    ? const JsonNull()
    : JsonList.items([for (final n in names) JsonText(n)].lock);

/// The columns a parameter of several holds: the names of a list, or of a
/// text joined with commas (an older flow, a config written by hand).
List<String> columnNamesOf(JsonValue v) => switch (v) {
  JsonList(:final names) => names,
  JsonText(:final text) => [
    for (final n in text.split(','))
      if (n.trim().isNotEmpty) n.trim(),
  ],
  _ => const [],
};

/// The columns of a text typed whole (the value viewer): a JSON list is
/// that list, any other text is names with commas between.
List<String> columnNamesTyped(String text) =>
    switch (typedText(text.trim(), FieldEdit.json)) {
      final JsonList list when text.trim().startsWith('[') => columnNamesOf(
        list,
      ),
      _ => columnNamesOf(JsonText(text)),
    };
