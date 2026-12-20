import 'package:models/plain_value.dart';

import '../kept.dart';

/// A table of the flow engine (ADR 0044 §2) read for showing: its columns
/// in order and its rows as cells by column, [PlainValueNothing] where a
/// row lacks one.
final class TableValue {
  const TableValue(this.columns, this.rows);

  final List<String> columns;

  /// Every row, each with one cell per column.
  final List<List<PlainValue>> rows;
}

/// [v] (a value as a sample holds it) as a table, or null when it is none.
///
/// - `{columns: [...], rows: [...]}`, as `Table::to_value` writes it
///   (`crates/wyrm-flow/src/blocks/table.rs`: `columns` an array of texts,
///   each row a map of every column; a row may also be a list, cells by
///   position, as `Table::from_value` takes it);
/// - with [rowsOfMaps], also a list of maps (the rows of `list_children`,
///   `load_history`, a `split`): its columns are the keys in the order they
///   first appear. Without it a list stays a list: a value elsewhere (the
///   Explorer) is not read as a table by its shape alone.
///
/// Read once per value: the same value gives the same [TableValue].
TableValue? tableValueOf(PlainValue? v, {bool rowsOfMaps = false}) {
  if (v is! PlainValueMap && v is! PlainValueList) {
    return null;
  }
  final cache = rowsOfMaps ? _ofMaps : _tables;
  return (cache[v!] ??= Kept(_read(v, rowsOfMaps: rowsOfMaps))).value;
}

final _tables = Expando<Kept<TableValue?>>('tables');
final _ofMaps = Expando<Kept<TableValue?>>('tables of maps');

/// The fields of a map by key, in its order.
Map<String, PlainValue> _fields(PlainValueMap m) => {
  for (final e in m.entries) e.key: e.value,
};

TableValue? _read(PlainValue v, {required bool rowsOfMaps}) {
  switch (v) {
    case PlainValueMap(:final entries) when entries.length == 2:
      final m = _fields(v);
      final cols = m['columns'];
      final rs = m['rows'];
      if (cols is! PlainValueList || rs is! PlainValueList) {
        return null;
      }
      final columns = [
        for (final c in cols.items)
          if (c case PlainValueText(:final text)) text else '',
      ];
      if (cols.items.any((c) => c is! PlainValueText)) {
        return null;
      }
      final rows = <List<PlainValue>>[];
      for (final r in rs.items) {
        switch (r) {
          case PlainValueMap():
            final cells = _fields(r);
            rows.add([
              for (final c in columns) cells[c] ?? const PlainValue.nothing(),
            ]);
          case PlainValueList(:final items):
            rows.add([
              for (var i = 0; i < columns.length; i++)
                if (i < items.length) items[i] else const PlainValue.nothing(),
            ]);
          default:
            return null;
        }
      }
      return TableValue(columns, rows);
    case PlainValueList(:final items)
        when rowsOfMaps &&
            items.isNotEmpty &&
            items.every((r) => r is PlainValueMap):
      final maps = [
        for (final r in items)
          if (r case final PlainValueMap m) _fields(m),
      ];
      final columns = <String>[];
      for (final r in maps) {
        for (final k in r.keys) {
          if (!columns.contains(k)) {
            columns.add(k);
          }
        }
      }
      return TableValue(columns, [
        for (final r in maps)
          [for (final c in columns) r[c] ?? const PlainValue.nothing()],
      ]);
    default:
      return null;
  }
}
