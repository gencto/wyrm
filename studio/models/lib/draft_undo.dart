/// Whether an accepted draft can be undone.
enum DraftUndo {
  possible,

  /// Somebody changed since what the draft had changed.
  changed,

  /// The project was new and is open in the builder: it cannot be removed
  /// under it.
  openInBuilder,

  /// There is nothing to undo: it was not accepted, or it is a flow, which
  /// was only opened in the editor.
  none,
}
