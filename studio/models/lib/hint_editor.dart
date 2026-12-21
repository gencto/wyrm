/// How the flow catalog asks a parameter to be edited beyond the editors
/// of spec 02 (spec 06 0.2.46 `editor`, ADR 0077 §5).
enum HintEditor {
  /// One column of the table on the port the hint names.
  column('column'),

  /// Several columns of that table, in an order.
  columns('columns'),

  /// The id of a block of this flow, of the type the hint names.
  nodeRef('node_ref');

  const HintEditor(this.wire);

  /// The catalog's name of the editor.
  final String wire;

  static HintEditor? fromWire(String s) => switch (s) {
    _ when s == column.wire => column,
    _ when s == columns.wire => columns,
    _ when s == nodeRef.wire => nodeRef,
    _ => null,
  };
}
