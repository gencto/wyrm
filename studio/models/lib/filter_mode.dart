/// What a filter does with the rows that pass its conditions (spec 06
/// 0.2.46 `table_filter.mode`).
enum FilterMode {
  /// They stay on `out`.
  keep('keep'),

  /// They go to `rest`.
  remove('remove');

  const FilterMode(this.wire);

  /// Its name in a config.
  final String wire;

  static FilterMode? fromWire(String s) =>
      values.where((m) => m.wire == s).firstOrNull;
}
