import 'dart:convert';

import 'package:equatable/equatable.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/cond_match.dart';
import 'package:models/cond_op.dart';
import 'package:models/field_hint.dart';
import 'package:models/filter_mode.dart';
import 'package:models/hint_editor.dart';
import 'package:models/item_spec.dart';
import 'package:models/json_value.dart';
import 'package:models/param_spec.dart';
import 'package:models/plain_value.dart';
import 'package:models/value_kind.dart';

import '../decode/table_value.dart';
import 'flow_canvas.dart';

// The table blocks of spec 06 0.2.46 (ADR 0077) as the editor reads them:
// the conditions of a filter and of the table editors, the columns of a
// live table and their kinds, the rows of a map of cells. Which block has
// which of them is the catalog's word (`items`, `keys`, `editor`); nothing
// here names a block type.

// ---------- the wire names of a condition ----------

/// The keys of an item of `conditions`: a condition `{column, op, value}`
/// or a group `{match, conditions}` (docs/flow-blocks.md, "Filter with
/// conditions"). Read and written here only: a condition is a [Cond] from
/// here on.
const condColumnKey = 'column';
const condOpKey = 'op';
const condValueKey = 'value';
const condMatchKey = 'match';
const condListKey = 'conditions';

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
  final CondOperator op;

  /// Its constant, as the config holds it.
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

  final CondMatch match;
  final List<Cond> conditions;
}

/// How a list or a group joins: its `match`, else every condition
/// ([CondMatch.all], the engine's default).
CondMatch condMatchOf(JsonValue? v) =>
    CondMatch.fromWire(_text(v)) ?? CondMatch.all;

/// What a filter does with the rows that pass: its `mode`, else it keeps
/// them (the engine's default).
FilterMode filterModeOf(JsonValue? v) =>
    FilterMode.fromWire(_text(v)) ?? FilterMode.keep;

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
    op: CondOperator(_text(f[condOpKey])),
    value: f[condValueKey] ?? const JsonNull(),
  );
  return [
    if (v case JsonList(:final items))
      for (final item in items)
        if (item case JsonMap(:final fields))
          if (fields[condListKey] case JsonList(items: final inner))
            CondGroup(
              condMatchOf(fields[condMatchKey]),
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

// ---------- what an operator compares with ----------

/// What an operator takes beside its column.
enum CondTakes {
  /// Nothing (`is_empty`, `is_true`).
  nothing,

  /// One value.
  value,

  /// A list of items (`in`), [maxInItems] at most.
  list,

  /// A pair `[low, high]` (`between`).
  pair,
}

/// What [op] takes: nothing when the catalog [ops] says so (`no_value`),
/// else by the operator. One this Studio does not know takes one value.
CondTakes condTakesOf(CondOperator op, ItemSpec? ops) {
  if (ops?.noValue.contains(op.wire) ?? false) {
    return CondTakes.nothing;
  }
  return switch (op.known) {
    CondOp.oneOf => CondTakes.list,
    CondOp.between => CondTakes.pair,
    final k? when ops == null && _takesNone(k) => CondTakes.nothing,
    _ => CondTakes.value,
  };
}

bool _takesNone(CondOp op) =>
    op.suits == ValueKind.flag || op.suits == ValueKind.any;

/// Whether [op] compares texts (`equals` `5` compares with the text `5`):
/// the catalog's group of it, else the operator's own.
bool _textual(CondOperator op, ItemSpec? ops) =>
    ops?.groups[ValueKind.text]?.contains(op.wire) ??
    op.known?.suits == ValueKind.text;

/// What a condition's one value reads in its field: a text as it is, else
/// JSON (`5`, `true`, `[1,2]`).
String condValueText(JsonValue v) => _text(v);

/// The items of the value of a list operator, each as its text: the items
/// of a list, or of a text with commas between (as the engine splits it);
/// one other value is one item.
List<String> condListTexts(JsonValue v) => switch (v) {
  JsonNull() => const [],
  JsonList(:final items) => [for (final x in items) _text(x)],
  JsonText(:final text) => [for (final x in text.split(',')) x.trim()],
  final one => [_text(one)],
};

/// The two ends of the value of a pair operator, as their texts.
final class CondPairText {
  const CondPairText(this.low, this.high);

  final String low;
  final String high;
}

/// The pair [v] as its two texts. A value that is no pair (a text, a list
/// of another length) is shown whole at the low end, so nothing of it is
/// hidden; [condProblemOf] says it is none.
CondPairText condPairTexts(JsonValue v) => switch (v) {
  JsonNull() => const CondPairText('', ''),
  JsonList(:final items) when items.length == 2 => CondPairText(
    _text(items[0]),
    _text(items[1]),
  ),
  JsonList(:final items) when items.length == 1 => CondPairText(
    _text(items[0]),
    '',
  ),
  final other => CondPairText(_text(other), ''),
};

/// What is wrong with a condition's constant, which the engine takes and
/// then matches no row with.
enum CondProblem {
  /// A pair operator whose value is not two numbers.
  pair,
}

/// What is wrong with the constant of [c]; null: nothing, or it has none
/// yet.
CondProblem? condProblemOf(Cond c, ItemSpec? ops) {
  if (condTakesOf(c.op, ops) != CondTakes.pair || c.value is JsonNull) {
    return null;
  }
  return switch (c.value) {
    JsonList(:final items)
        when items.length == 2 && items.every((x) => x is JsonNumber) =>
      null,
    _ => CondProblem.pair,
  };
}

// ---------- a list of conditions as it is edited ----------

/// The value of a condition as the builder hands it on.
sealed class CondValueEdit extends Equatable {
  const CondValueEdit();
}

/// One value, as its text.
final class CondTextEdit extends CondValueEdit {
  const CondTextEdit(this.text);

  final String text;

  @override
  List<Object?> get props => [text];
}

/// The items of a list operator, each as its text.
final class CondItemsEdit extends CondValueEdit {
  const CondItemsEdit(this.items);

  final IList<String> items;

  @override
  List<Object?> get props => [items];
}

/// The two ends of a pair operator.
final class CondPairEdit extends CondValueEdit {
  const CondPairEdit(this.low, this.high);

  final String low;
  final String high;

  @override
  List<Object?> get props => [low, high];
}

/// One condition as the builder hands it on. [from] is the number it had
/// in the list the builder read (null: a new one): the wire into its port
/// `value.<n>` and the port's pin follow it to its new number.
final class CondEdit extends Equatable {
  const CondEdit({
    required this.column,
    required this.op,
    required this.value,
    this.from,
  });

  final int? from;
  final String column;
  final CondOperator op;
  final CondValueEdit value;

  @override
  List<Object?> get props => [from, column, op, value];
}

/// An item of the list the builder hands on.
sealed class CondItemEdit extends Equatable {
  const CondItemEdit();
}

final class CondOneEdit extends CondItemEdit {
  const CondOneEdit(this.cond);

  final CondEdit cond;

  @override
  List<Object?> get props => [cond];
}

final class CondGroupEdit extends CondItemEdit {
  const CondGroupEdit(this.match, this.conditions);

  final CondMatch match;
  final IList<CondEdit> conditions;

  @override
  List<Object?> get props => [match, conditions];
}

/// A list of conditions to write: the config's value, and where each
/// condition of the list before went ([moved]: its old number → its new
/// one; a number without an entry is a condition that left).
final class CondWrite {
  const CondWrite(this.value, this.moved);

  final JsonValue value;
  final Map<int, int> moved;
}

/// A text typed for one value of an operator: a text for a [textual]
/// operator (`equals` `5` compares with the text; a space is a text),
/// else JSON when it reads as JSON (`5`, `true`), else the text. Nothing
/// typed is no value.
JsonValue _typedOne(String text, {required bool textual}) {
  if (textual) {
    return text.isEmpty ? const JsonNull() : JsonText(text);
  }
  return text.trim().isEmpty
      ? const JsonNull()
      : typedText(text.trim(), FieldEdit.any);
}

/// The constant of the edited condition [e] as the engine reads it. What
/// was not edited stays as the config held it ([was], the condition [e]
/// came from): a value is typed again only when its text, or its
/// operator, changed.
JsonValue condValueOf(CondEdit e, Cond? was, ItemSpec? ops) {
  final takes = condTakesOf(e.op, ops);
  final kept = was != null && was.op == e.op ? was.value : null;
  switch ((takes, e.value)) {
    case (CondTakes.nothing, _):
      return const JsonNull();
    case (CondTakes.list, CondItemsEdit(:final items)):
      if (items.isEmpty) {
        return const JsonNull();
      }
      if (kept != null && _same(condListTexts(kept), items)) {
        return kept;
      }
      // An item that stood in the list stays the value it was (a number).
      final before = <String, JsonValue>{
        if (kept case JsonList(items: final old))
          for (final x in old) _text(x): x,
      };
      return JsonList.items(
        [for (final i in items) before[i] ?? JsonText(i)].lock,
      );
    case (CondTakes.pair, CondPairEdit(:final low, :final high)):
      if (low.trim().isEmpty && high.trim().isEmpty) {
        return const JsonNull();
      }
      if (kept != null) {
        final p = condPairTexts(kept);
        if (p.low == low && p.high == high) {
          return kept;
        }
      }
      return JsonList.items(
        [_typedOne(low, textual: false), _typedOne(high, textual: false)].lock,
      );
    case (_, final v):
      // The builder's form is not the operator's (the operator changed and
      // the value was not typed again): its text.
      final text = switch (v) {
        CondTextEdit(:final text) => text,
        CondItemsEdit(:final items) => items.join(','),
        CondPairEdit(:final low, :final high) => [
          low,
          high,
        ].where((x) => x.isNotEmpty).join(','),
      };
      if (kept != null && condValueText(kept) == text) {
        return kept;
      }
      return takes == CondTakes.list
          ? (text.trim().isEmpty ? const JsonNull() : JsonText(text))
          : _typedOne(text, textual: _textual(e.op, ops));
  }
}

bool _same(List<String> a, IList<String> b) =>
    a.length == b.length &&
    [for (final (i, x) in a.indexed) x == b[i]].every((x) => x);

/// The list of conditions [edits] as the engine reads it, over the list
/// [stored] they were read from: each value by its operator
/// ([condValueOf], with the catalog's [ops]), a column without the spaces
/// around it, and where each condition of [stored] went.
CondWrite conditionsOfEdits(
  IList<CondItemEdit> edits,
  JsonValue? stored,
  ItemSpec? ops,
) {
  final before = flatConditionsOf(stored);
  final moved = <int, int>{};
  var n = 0;
  JsonValue cond(CondEdit e) {
    final from = e.from;
    final was = from != null && from >= 0 && from < before.length
        ? before[from]
        : null;
    // The first condition that claims a number has it.
    if (was != null && !moved.containsKey(was.index)) {
      moved[was.index] = n;
    }
    n++;
    final value = condValueOf(e, was, ops);
    return JsonMap.fields(
      {
        condColumnKey: JsonText(e.column.trim()),
        condOpKey: JsonText(e.op.wire),
        if (value is! JsonNull) condValueKey: value,
      }.lock,
    );
  }

  return CondWrite(
    JsonList.items(
      [
        for (final item in edits)
          switch (item) {
            CondOneEdit(cond: final c) => cond(c),
            CondGroupEdit(:final match, :final conditions) => JsonMap.fields(
              {
                condMatchKey: JsonText(match.wire),
                condListKey: JsonList.items(
                  [for (final c in conditions) cond(c)].lock,
                ),
              }.lock,
            ),
          },
      ].lock,
    ),
    moved,
  );
}

/// A list of conditions typed whole as JSON ([typed], the value viewer):
/// written as it is. Its conditions keep their numbers; one past the end
/// of the new list left.
CondWrite conditionsTyped(JsonValue typed, JsonValue? stored) {
  final count = flatConditionsOf(typed).length;
  return CondWrite(typed, {
    for (final c in flatConditionsOf(stored))
      if (c.index < count) c.index: c.index,
  });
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
    if (c.op.known == CondOp.oneOf &&
        condListTexts(c.value).length > maxInItems) {
      return CondRefusal.tooManyItems;
    }
  }
  return null;
}

// ---------- the ports of a list or of a map, as it changes ----------

/// The ports `<prefix><n>` of the conditions of a block after a
/// [CondWrite]: [port] under its new number, or null when its condition
/// left. A port of another family is itself.
String? movedIndexPort(String port, String prefix, Map<int, int> moved) {
  if (!port.startsWith(prefix)) {
    return port;
  }
  final n = int.tryParse(port.substring(prefix.length));
  if (n == null) {
    return port;
  }
  return switch (moved[n]) {
    final to? => '$prefix$to',
    null => null,
  };
}

/// Where the keys of a map went when it was typed again, [before] → [after]
/// (`cells`: a column and its port `cell.<column>`): a key that stays is
/// itself; when one key left and one came, the one is the other under its
/// new name; any other key that left has no entry.
Map<String, String> movedKeys(Iterable<String> before, Iterable<String> after) {
  final was = before.toSet();
  final now = after.toSet();
  final gone = was.difference(now);
  final came = now.difference(was);
  return {
    for (final k in was)
      if (now.contains(k)) k: k,
    if (gone.length == 1 && came.length == 1) gone.single: came.single,
  };
}

/// [port] of a family of keyed ports `<prefix><key>` after its map was
/// typed again ([moved], [movedKeys]): under its key's new name, or null
/// when the key left. A port of another family is itself.
String? movedKeyPort(String port, String prefix, Map<String, String> moved) {
  if (!port.startsWith(prefix)) {
    return port;
  }
  return switch (moved[port.substring(prefix.length)]) {
    final to? => '$prefix$to',
    null => null,
  };
}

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
/// text, the ones any cell takes, and the ones the catalog puts in no
/// group this Studio knows (a newer engine's). A column of no known kind,
/// or a catalog without groups, takes every operator.
List<CondOperator> operatorsFor(ItemSpec ops, ColumnKind kind) {
  List<String> of(ValueKind group) => ops.groups[group]?.unlock ?? const [];
  final own = switch (kind) {
    ColumnKind.number => [...of(ValueKind.number), ...of(ValueKind.time)],
    ColumnKind.text => [...of(ValueKind.text), ...of(ValueKind.time)],
    ColumnKind.boolean => of(ValueKind.flag),
    ColumnKind.unknown => const <String>[],
  };
  final all = [for (final c in ops.choices) CondOperator(c)];
  if (own.isEmpty) {
    return all;
  }
  final grouped = {for (final g in ops.groups.values) ...g};
  final suited = {...own, ...of(ValueKind.any)};
  return [
    for (final c in all)
      if (suited.contains(c.wire) || !grouped.contains(c.wire)) c,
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
