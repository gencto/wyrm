import 'package:business/wyrm/mappers/table_blocks.dart';
import 'package:fast_immutable_collections/fast_immutable_collections.dart';
import 'package:models/cond_match.dart';
import 'package:models/cond_op.dart';
import 'package:models/filter_mode.dart';
import 'package:ui/flows/condition_words.dart';
import 'package:ui/flows/row_value.dart';

// The conditions of the table blocks (ADR 0077, flow-editor.md §29) between
// the domain and what the builder draws and hands on: one exhaustive
// switch per enum, each way. An operator this Studio has no word for
// crosses under the engine's own name.

/// An operator as the builder says it.
extension CondOpVm on CondOp {
  ConditionOp get vm => switch (this) {
    CondOp.eq => ConditionOp.eq,
    CondOp.ne => ConditionOp.ne,
    CondOp.lt => ConditionOp.lt,
    CondOp.le => ConditionOp.le,
    CondOp.gt => ConditionOp.gt,
    CondOp.ge => ConditionOp.ge,
    CondOp.between => ConditionOp.between,
    CondOp.equals => ConditionOp.equals,
    CondOp.contains => ConditionOp.contains,
    CondOp.startsWith => ConditionOp.startsWith,
    CondOp.endsWith => ConditionOp.endsWith,
    CondOp.matches => ConditionOp.matches,
    CondOp.oneOf => ConditionOp.oneOf,
    CondOp.isTrue => ConditionOp.isTrue,
    CondOp.isFalse => ConditionOp.isFalse,
    CondOp.isEmpty => ConditionOp.isEmpty,
    CondOp.hasValue => ConditionOp.hasValue,
    CondOp.before => ConditionOp.before,
    CondOp.after => ConditionOp.after,
  };
}

/// The builder's operator as the domain's.
extension ConditionOpDomain on ConditionOp {
  CondOp get domain => switch (this) {
    ConditionOp.eq => CondOp.eq,
    ConditionOp.ne => CondOp.ne,
    ConditionOp.lt => CondOp.lt,
    ConditionOp.le => CondOp.le,
    ConditionOp.gt => CondOp.gt,
    ConditionOp.ge => CondOp.ge,
    ConditionOp.between => CondOp.between,
    ConditionOp.equals => CondOp.equals,
    ConditionOp.contains => CondOp.contains,
    ConditionOp.startsWith => CondOp.startsWith,
    ConditionOp.endsWith => CondOp.endsWith,
    ConditionOp.matches => CondOp.matches,
    ConditionOp.oneOf => CondOp.oneOf,
    ConditionOp.isTrue => CondOp.isTrue,
    ConditionOp.isFalse => CondOp.isFalse,
    ConditionOp.isEmpty => CondOp.isEmpty,
    ConditionOp.hasValue => CondOp.hasValue,
    ConditionOp.before => CondOp.before,
    ConditionOp.after => CondOp.after,
  };
}

/// The operator a condition names, as the builder refers to it.
extension CondOperatorRef on CondOperator {
  OperatorRef get ref => switch (known) {
    final op? => OperatorRef(op.vm),
    null => OperatorRef.named(wire),
  };
}

/// The builder's reference as the operator a condition names; none: no
/// operator.
CondOperator condOperatorOf(OperatorRef? ref) => switch (ref) {
  null => CondOperator.none,
  OperatorRef(:final op?) => CondOperator.of(op.domain),
  OperatorRef(:final name) => CondOperator(name),
};

extension CondMatchVm on CondMatch {
  ConditionMatch get vm => switch (this) {
    CondMatch.all => ConditionMatch.all,
    CondMatch.any => ConditionMatch.any,
  };
}

extension ConditionMatchDomain on ConditionMatch {
  CondMatch get domain => switch (this) {
    ConditionMatch.all => CondMatch.all,
    ConditionMatch.any => CondMatch.any,
  };
}

extension FilterModeVm on FilterMode {
  PassMode get vm => switch (this) {
    FilterMode.keep => PassMode.keep,
    FilterMode.remove => PassMode.remove,
  };
}

extension PassModeDomain on PassMode {
  FilterMode get domain => switch (this) {
    PassMode.keep => FilterMode.keep,
    PassMode.remove => FilterMode.remove,
  };
}

extension CondTakesVm on CondTakes {
  ConditionTakes get vm => switch (this) {
    CondTakes.nothing => ConditionTakes.nothing,
    CondTakes.value => ConditionTakes.value,
    CondTakes.list => ConditionTakes.list,
    CondTakes.pair => ConditionTakes.pair,
  };
}

extension CondProblemVm on CondProblem {
  ConditionProblem get vm => switch (this) {
    CondProblem.pair => ConditionProblem.pair,
  };
}

/// The list the builder hands on, as the editor writes it.
IList<CondItemEdit> condEditsOf(List<ConditionItemEdit> items) => [
  for (final i in items)
    switch (i) {
      ConditionOneEdit(:final condition) => CondOneEdit(_edit(condition)),
      ConditionGroupEdit(:final match, :final conditions) => CondGroupEdit(
        match.domain,
        [for (final c in conditions) _edit(c)].lock,
      ),
    },
].lock;

CondEdit _edit(ConditionEdit c) => CondEdit(
  from: c.from,
  column: c.column,
  op: condOperatorOf(c.op),
  value: switch (c.value) {
    ConditionTextEdit(:final text) => CondTextEdit(text),
    ConditionItemsEdit(:final items) => CondItemsEdit(items.lock),
    ConditionPairEdit(:final low, :final high) => CondPairEdit(low, high),
  },
);
