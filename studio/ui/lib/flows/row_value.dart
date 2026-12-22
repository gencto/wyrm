import 'package:equatable/equatable.dart';

import 'condition_words.dart';

/// What an inspector row is set to when it is not typed as a text
/// (`RowTyped.value`): the editor of the row hands its own typed value on,
/// and the app knows what parameter stands there.
sealed class RowValue extends Equatable {
  const RowValue();
}

/// Several columns, in their order (`ColumnsField`).
final class RowColumns extends RowValue {
  const RowColumns(this.names);

  final List<String> names;

  @override
  List<Object?> get props => [names];
}

/// A list of conditions (`ConditionBuilder`).
final class RowConditions extends RowValue {
  const RowConditions(this.items);

  final List<ConditionItemEdit> items;

  @override
  List<Object?> get props => [items];
}

/// How the conditions join.
final class RowMatch extends RowValue {
  const RowMatch(this.match);

  final ConditionMatch match;

  @override
  List<Object?> get props => [match];
}

/// What happens to the rows that pass.
final class RowMode extends RowValue {
  const RowMode(this.mode);

  final PassMode mode;

  @override
  List<Object?> get props => [mode];
}

/// An operator as a condition names it: one the builder has words for
/// ([op]), or one it has none for, under the engine's own [name] (a newer
/// engine's operator is shown and kept as it is).
final class OperatorRef extends Equatable {
  const OperatorRef(ConditionOp this.op) : name = '';
  const OperatorRef.named(this.name) : op = null;

  final ConditionOp? op;
  final String name;

  String get label => op?.label ?? name;

  @override
  List<Object?> get props => [op, name];
}

/// The value of an edited condition, in the form its operator takes.
sealed class ConditionValueEdit extends Equatable {
  const ConditionValueEdit();
}

final class ConditionTextEdit extends ConditionValueEdit {
  const ConditionTextEdit(this.text);

  final String text;

  @override
  List<Object?> get props => [text];
}

final class ConditionItemsEdit extends ConditionValueEdit {
  const ConditionItemsEdit(this.items);

  final List<String> items;

  @override
  List<Object?> get props => [items];
}

final class ConditionPairEdit extends ConditionValueEdit {
  const ConditionPairEdit(this.low, this.high);

  final String low;
  final String high;

  @override
  List<Object?> get props => [low, high];
}

/// One condition as the builder hands it on. [from] is its number in the
/// list the builder drew (null: a new one), so what belongs to it (the
/// wire into its value port) follows it.
final class ConditionEdit extends Equatable {
  const ConditionEdit({
    required this.column,
    required this.op,
    required this.value,
    this.from,
  });

  final int? from;
  final String column;

  /// Null: none picked yet.
  final OperatorRef? op;
  final ConditionValueEdit value;

  @override
  List<Object?> get props => [from, column, op, value];
}

/// An item of the list the builder hands on.
sealed class ConditionItemEdit extends Equatable {
  const ConditionItemEdit();
}

final class ConditionOneEdit extends ConditionItemEdit {
  const ConditionOneEdit(this.condition);

  final ConditionEdit condition;

  @override
  List<Object?> get props => [condition];
}

final class ConditionGroupEdit extends ConditionItemEdit {
  const ConditionGroupEdit(this.match, this.conditions);

  final ConditionMatch match;
  final List<ConditionEdit> conditions;

  @override
  List<Object?> get props => [match, conditions];
}
