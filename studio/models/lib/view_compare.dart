/// How a condition of a view compares the value at its key with its own
/// (docs/design/specs/genui-views.md §3.4): the property of the condition
/// that carries the value names the comparison.
enum ViewCompare {
  /// `{path, equals}`: the same value.
  equals('equals'),

  /// `{path, not}`: any other value.
  not('not'),

  /// `{path, above}`: a number greater than it.
  above('above'),

  /// `{path, below}`: a number less than it.
  below('below');

  const ViewCompare(this.wire);

  /// The property's name in a document.
  final String wire;
}
