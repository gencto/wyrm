/// What a page, an HTML file or a flow of a draft does with a key.
enum DraftUseKind {
  /// It reads the value, the history or the children.
  read,

  /// It reads a stored query (`dql:<name>`).
  query,

  /// It loads a picture from an address outside the tree.
  load,

  /// It sets the value.
  set,

  /// It runs one action.
  act,

  /// It sets the value and runs any action (an HTML file's `writes`).
  command,
}
