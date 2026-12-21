/// How the conditions of a list, or of a group, join (spec 06 0.2.46;
/// `Match` in the engine's `cond.rs`).
enum CondMatch {
  /// Every condition holds. What a list without a `match` means.
  all('all'),

  /// One of them holds.
  any('any');

  const CondMatch(this.wire);

  /// Its name in a config.
  final String wire;

  static CondMatch? fromWire(String s) =>
      values.where((m) => m.wire == s).firstOrNull;
}
