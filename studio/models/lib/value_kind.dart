/// The kind of value an operator of a condition suits: how the flow
/// catalog groups the operators (spec 06 0.2.46 `items[].groups`; `Suits`
/// in the engine's `cond.rs`).
enum ValueKind {
  number('number'),
  text('text'),
  flag('bool'),
  any('any'),
  time('time');

  const ValueKind(this.wire);

  /// The catalog's name of the kind.
  final String wire;

  static ValueKind? fromWire(String s) =>
      values.where((k) => k.wire == s).firstOrNull;
}
