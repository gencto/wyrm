import 'package:localization/localization.dart';

/// The operators of a condition of a table block (flow-editor.md §29) as
/// the builder says them: a sign for a comparison, else words.
enum ConditionOp {
  eq,
  ne,
  lt,
  le,
  gt,
  ge,
  between,
  equals,
  contains,
  startsWith,
  endsWith,
  matches,
  oneOf,
  isTrue,
  isFalse,
  isEmpty,
  hasValue,
  before,
  after;

  String get label => switch (this) {
    eq => '=',
    ne => '≠',
    lt => '<',
    le => '≤',
    gt => '>',
    ge => '≥',
    between => S.current.condOpBetween,
    equals => S.current.condOpEquals,
    contains => S.current.condOpContains,
    startsWith => S.current.condOpStartsWith,
    endsWith => S.current.condOpEndsWith,
    matches => S.current.condOpMatches,
    oneOf => S.current.condOpOneOf,
    isTrue => S.current.condOpIsTrue,
    isFalse => S.current.condOpIsFalse,
    isEmpty => S.current.condOpIsEmpty,
    hasValue => S.current.condOpHasValue,
    before => S.current.condOpBefore,
    after => S.current.condOpAfter,
  };
}

/// How the conditions of a list or of a group join.
enum ConditionMatch {
  all,
  any;

  String get label => switch (this) {
    all => S.current.condMatchAll,
    any => S.current.condMatchAny,
  };
}

/// What a filter does with the rows that pass.
enum PassMode {
  keep,
  remove;

  String get label => switch (this) {
    keep => S.current.condModeKeep,
    remove => S.current.condModeRemove,
  };
}

/// What an operator compares its column with: the form of its value field.
enum ConditionTakes {
  /// Nothing: the condition has no value.
  nothing,

  /// One value: a text field.
  value,

  /// A list of items: a chip per item.
  list,

  /// A pair: a field for each end.
  pair,
}

/// What is wrong with the value of a condition, said under it.
enum ConditionProblem {
  /// A pair that is not two numbers: no row matches it.
  pair;

  String get label => switch (this) {
    pair => S.current.condPairBad,
  };
}
