import 'value_kind.dart';

/// The operator of a condition of a table block, as the engine names it
/// (spec 06 0.2.46, ADR 0077 §3; `CondOp` in the engine's `cond.rs`).
enum CondOp {
  eq('eq', ValueKind.number),
  ne('ne', ValueKind.number),
  lt('lt', ValueKind.number),
  le('le', ValueKind.number),
  gt('gt', ValueKind.number),
  ge('ge', ValueKind.number),

  /// Its value is a pair `[low, high]`, both included.
  between('between', ValueKind.number),
  equals('equals', ValueKind.text),
  contains('contains', ValueKind.text),
  startsWith('starts_with', ValueKind.text),
  endsWith('ends_with', ValueKind.text),

  /// Its value is a bounded pattern.
  matches('matches', ValueKind.text),

  /// `in`: its value is a list, or a text of items with commas between.
  oneOf('in', ValueKind.text),
  isTrue('is_true', ValueKind.flag),
  isFalse('is_false', ValueKind.flag),
  isEmpty('is_empty', ValueKind.any),
  hasValue('has_value', ValueKind.any),
  before('before', ValueKind.time),
  after('after', ValueKind.time);

  const CondOp(this.wire, this.suits);

  /// The operator's name in a config.
  final String wire;

  /// The kind of column it is offered for when the catalog does not group
  /// its operators.
  final ValueKind suits;

  /// The sign of a comparison, the same in every language; null for an
  /// operator that is said in words.
  String? get sign => switch (this) {
    eq => '=',
    ne => '≠',
    lt => '<',
    le => '≤',
    gt => '>',
    ge => '≥',
    _ => null,
  };

  static CondOp? fromWire(String s) =>
      values.where((o) => o.wire == s).firstOrNull;
}

/// The operator a condition names: one of [CondOp], or the name of one
/// this Studio does not know (a newer engine's), which is kept and shown
/// as it is.
final class CondOperator {
  const CondOperator(this.wire);

  CondOperator.of(CondOp op) : wire = op.wire;

  /// No operator picked yet.
  static const none = CondOperator('');

  /// Its name in a config.
  final String wire;

  /// The operator, when this Studio knows it.
  CondOp? get known => CondOp.fromWire(wire);

  bool get isNone => wire.isEmpty;

  @override
  bool operator ==(Object other) => other is CondOperator && other.wire == wire;

  @override
  int get hashCode => wire.hashCode;

  @override
  String toString() => wire;
}
