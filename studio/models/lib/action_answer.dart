import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:freezed_annotation/freezed_annotation.dart';

part 'action_answer.freezed.dart';

/// The answer of one run of a node's action, as Explorer shows it under the
/// action cards: a table when the rows are records, else the rows as JSON
/// lines.
@freezed
abstract class ActionAnswer with _$ActionAnswer {
  const factory ActionAnswer({
    /// The records' fields, in the order first seen (at most six).
    @Default(IListConst([])) IList<String> columns,

    /// One cell per column, as text; empty when the answer is no table.
    @Default(IListConst([])) IList<IList<String>> rows,

    /// How many rows the action answered.
    @Default(0) int count,

    /// Each row as indented JSON, split into lines.
    @Default(IListConst([])) IList<String> lines,

    /// How many of [lines] each row answered takes, in order: with it the
    /// lines are the whole answer, row by row, as it came (a file of it is
    /// written from them, nothing is kept twice).
    @Default(IListConst([])) IList<int> rowLines,

    /// The JSON document the answer is (an `export`), to the letter: what
    /// the `import` of the same node takes. [lines] show it indented.
    /// Null for every other answer.
    String? document,
  }) = _ActionAnswer;
}
